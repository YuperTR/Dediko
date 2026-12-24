//! WebSocket bağlantılarının merkezi. Kim bağlı, kime ne gönderilecek.
//!
//! Her bağlantının bir kanalı (mpsc) var; olaylar bir kez JSON'a çevrilip
//! ilgili kullanıcıların tüm bağlantılarına (sekmelerine) gönderilir.

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

use shared::{ServerEvent, VoiceMember, VoiceRoom};
use sqlx::PgPool;
use tokio::sync::mpsc::UnboundedSender;
use uuid::Uuid;

pub type Outbox = UnboundedSender<Arc<str>>;

struct Conn {
    id: u64,
    /// Bağlantının açıldığı oturum; çıkışta o oturumun bağlantıları kapatılır.
    session_id: Uuid,
    outbox: Outbox,
}

#[derive(Default)]
pub struct Hub {
    /// Kullanıcı id → açık bağlantıları (her sekme bir bağlantı).
    connections: Mutex<HashMap<Uuid, Vec<Conn>>>,
    next_id: AtomicU64,
    /// Sesli odalar: oda id → (sunucu, katılanlar). Bellekte durur; sunucu kapanınca boşalır.
    voice: Mutex<HashMap<Uuid, Room>>,
}

/// Odanın sunucusu (grup odasında yok) ve içindekiler.
type Room = (Option<Uuid>, Vec<VoiceMember>);

impl Hub {
    /// Yeni bağlantıyı kaydeder. Kullanıcının ilk bağlantısıysa `first: true`.
    /// Yeni bağlantıya numara verir; `register`'dan önce, Ready olayına yazmak için.
    pub fn next_conn_id(&self) -> u64 {
        // 0 "bağlantı yok" demek, hiç verilmez.
        self.next_id.fetch_add(1, Ordering::Relaxed) + 1
    }

    pub fn register(&self, id: u64, user_id: Uuid, session_id: Uuid, outbox: Outbox) -> bool {
        let mut map = self.connections.lock().unwrap();
        let list = map.entry(user_id).or_default();
        list.push(Conn { id, session_id, outbox });
        list.len() == 1
    }

    /// Bu bağlantı açık ve bu kullanıcının mı?
    pub fn owns(&self, user_id: Uuid, conn_id: u64) -> bool {
        self.connections.lock().unwrap().get(&user_id).is_some_and(|l| l.iter().any(|c| c.id == conn_id))
    }

    /// Olayı tek bir bağlantıya (sekmeye) gönderir.
    pub fn send_to_conn(&self, user_id: Uuid, conn_id: u64, event: &ServerEvent) {
        let Ok(json) = serde_json::to_string(event) else { return };
        if let Some(c) = self.connections.lock().unwrap().get(&user_id).and_then(|l| l.iter().find(|c| c.id == conn_id)) {
            let _ = c.outbox.send(json.into());
        }
    }

    pub fn voice_room(&self, room: Uuid) -> Option<VoiceRoom> {
        self.voice.lock().unwrap().get(&room).map(|(server_id, members)| VoiceRoom { room, server_id: *server_id, members: members.clone() })
    }

    pub fn voice_rooms(&self) -> Vec<VoiceRoom> {
        let map = self.voice.lock().unwrap();
        map.iter().map(|(room, (server_id, members))| VoiceRoom { room: *room, server_id: *server_id, members: members.clone() }).collect()
    }

    /// Bağlantının bulunduğu oda.
    pub fn voice_room_of(&self, conn_id: u64) -> Option<(Uuid, VoiceMember)> {
        let map = self.voice.lock().unwrap();
        map.iter().find_map(|(room, (_, m))| m.iter().find(|x| x.conn == conn_id).map(|x| (*room, x.clone())))
    }

    /// Odaya ekler (aynı kişinin başka sekmesi ya da bu bağlantı başka odadaysa önce oradan çıkarır).
    /// Dönen: çıkılan odalar ve oda doluysa `Err`.
    pub fn voice_join(&self, room: Uuid, server_id: Option<Uuid>, member: VoiceMember, max: usize) -> Result<Vec<Uuid>, ()> {
        let mut map = self.voice.lock().unwrap();
        let full = map.get(&room).is_some_and(|(_, m)| m.iter().filter(|x| x.user_id != member.user_id).count() >= max);
        if full {
            return Err(());
        }
        let mut left = vec![];
        for (id, (_, m)) in map.iter_mut() {
            let before = m.len();
            m.retain(|x| x.conn != member.conn && x.user_id != member.user_id);
            if m.len() != before && *id != room {
                left.push(*id);
            }
        }
        map.entry(room).or_insert_with(|| (server_id, vec![])).1.push(member);
        Ok(left)
    }

    /// Bağlantıyı bulunduğu odadan çıkarır; oda boşalırsa silinir. Dönen: çıkılan oda.
    pub fn voice_leave(&self, conn_id: u64) -> Option<Uuid> {
        let mut map = self.voice.lock().unwrap();
        let room = map.iter().find(|(_, (_, m))| m.iter().any(|x| x.conn == conn_id)).map(|(r, _)| *r)?;
        let empty = map.get_mut(&room).map(|(_, m)| {
            m.retain(|x| x.conn != conn_id);
            m.is_empty()
        });
        if empty == Some(true) {
            map.remove(&room);
        }
        Some(room)
    }

    /// Kişiyi `pick` ile seçilen odalardan çıkarır. Dönen: (oda, sunucu, çıkarılan bağlantılar).
    pub fn voice_evict(&self, user: Uuid, pick: impl Fn(Uuid, Option<Uuid>) -> bool) -> Vec<(Uuid, Option<Uuid>, Vec<u64>)> {
        let mut map = self.voice.lock().unwrap();
        let mut out = vec![];
        for (room, (server, members)) in map.iter_mut() {
            if !pick(*room, *server) {
                continue;
            }
            let conns: Vec<u64> = members.iter().filter(|m| m.user_id == user).map(|m| m.conn).collect();
            if !conns.is_empty() {
                members.retain(|m| m.user_id != user);
                out.push((*room, *server, conns));
            }
        }
        map.retain(|_, (_, m)| !m.is_empty());
        out
    }

    /// Sunucu silindi: odaları da gider. Dönen: içlerindekiler.
    pub fn voice_close_server(&self, server: Uuid) -> Vec<VoiceMember> {
        let mut map = self.voice.lock().unwrap();
        let mut out = vec![];
        map.retain(|_, (s, members)| {
            if *s == Some(server) {
                out.append(members);
                false
            } else {
                true
            }
        });
        out
    }

    pub fn voice_close_room(&self, room: Uuid) {
        self.voice.lock().unwrap().remove(&room);
    }

    /// Odadaki birini susturur ya da susturmasını kaldırır. Dönen: o kişi.
    pub fn voice_silence(&self, room: Uuid, conn: u64, on: bool) -> Option<VoiceMember> {
        let mut map = self.voice.lock().unwrap();
        let m = map.get_mut(&room)?.1.iter_mut().find(|m| m.conn == conn)?;
        m.silenced = on;
        if on {
            m.mic = false;
        }
        Some(m.clone())
    }

    /// Mikrofon, kamera, ekran durumunu günceller. Dönen: odası.
    pub fn voice_media(&self, conn_id: u64, mic: bool, camera: bool, screen: bool, deafened: bool) -> Option<Uuid> {
        let mut map = self.voice.lock().unwrap();
        for (room, (_, m)) in map.iter_mut() {
            if let Some(x) = m.iter_mut().find(|x| x.conn == conn_id) {
                // Susturulan mikrofonunu açamaz.
                (x.mic, x.camera, x.screen, x.deafened) = (mic && !x.silenced, camera, screen, deafened);
                return Some(*room);
            }
        }
        None
    }

    /// Bağlantıyı siler. Kullanıcının son bağlantısıysa `true` (artık çevrimdışı).
    pub fn unregister(&self, user_id: Uuid, conn_id: u64) -> bool {
        let mut map = self.connections.lock().unwrap();
        // Kayıt yoksa (close_session zaten sildiyse) kullanıcının bağlantısı kalmamıştır.
        let Some(list) = map.get_mut(&user_id) else { return true };
        list.retain(|c| c.id != conn_id);
        if list.is_empty() {
            map.remove(&user_id);
            true
        } else {
            false
        }
    }

    /// Oturuma ait bütün bağlantıları kapatır (çıkış yapılınca). Kuyruğu
    /// bırakılan bağlantının yazma görevi biter ve bağlantı kapanır.
    pub fn close_session(&self, user_id: Uuid, session_id: Uuid) {
        let mut map = self.connections.lock().unwrap();
        if let Some(list) = map.get_mut(&user_id) {
            list.retain(|c| c.session_id != session_id);
            if list.is_empty() {
                map.remove(&user_id);
            }
        }
    }

    /// Kullanıcının bütün bağlantılarını kapatır (hesap silinince).
    pub fn close_user(&self, user_id: Uuid) {
        self.connections.lock().unwrap().remove(&user_id);
    }

    pub fn is_online(&self, user_id: Uuid) -> bool {
        self.connections.lock().unwrap().contains_key(&user_id)
    }

    /// Olayı verilen kullanıcıların bağlı olan tüm sekmelerine gönderir.
    pub fn send_to(&self, users: &[Uuid], event: &ServerEvent) {
        let json: Arc<str> = match serde_json::to_string(event) {
            Ok(j) => j.into(),
            Err(e) => {
                tracing::error!("olay JSON'a çevrilemedi: {e}");
                return;
            }
        };
        let map = self.connections.lock().unwrap();
        for user in users {
            for conn in map.get(user).into_iter().flatten() {
                // Gönderilemiyorsa bağlantı kapanıyordur; temizliği kendi görevi yapar.
                let _ = conn.outbox.send(json.clone());
            }
        }
    }

    pub fn send_to_user(&self, user: Uuid, event: &ServerEvent) {
        self.send_to(&[user], event);
    }

    /// Sunucunun tüm üyelerine gönderir.
    pub async fn send_to_server(&self, db: &PgPool, server_id: Uuid, event: &ServerEvent) {
        match server_member_ids(db, server_id).await {
            Ok(ids) => self.send_to(&ids, event),
            Err(e) => tracing::error!("üyeler alınamadı: {e}"),
        }
    }

    /// Kullanıcıyı görebilen herkese gönderir: ortak sunucudaki üyeler, arkadaşlar,
    /// DM'deki kişiler (arada engel yoksa) ve kendisi.
    pub async fn send_to_related(&self, db: &PgPool, user_id: Uuid, event: &ServerEvent) {
        let ids: Result<Vec<Uuid>, _> = sqlx::query_scalar(
            "SELECT m2.user_id FROM server_members m1
             JOIN server_members m2 ON m2.server_id = m1.server_id
             WHERE m1.user_id = $1
             UNION SELECT CASE WHEN user_a = $1 THEN user_b ELSE user_a END FROM friendships
             WHERE state = 'accepted' AND (user_a = $1 OR user_b = $1)
             UNION SELECT c2.user_id FROM conversation_members c1
             JOIN conversation_members c2 ON c2.conversation_id = c1.conversation_id
             WHERE c1.user_id = $1 AND NOT EXISTS (
                SELECT 1 FROM blocks b WHERE (b.blocker_id = $1 AND b.blocked_id = c2.user_id)
                                          OR (b.blocker_id = c2.user_id AND b.blocked_id = $1))
             UNION SELECT $1",
        )
        .bind(user_id)
        .fetch_all(db)
        .await;
        match ids {
            Ok(ids) => self.send_to(&ids, event),
            Err(e) => tracing::error!("ilgili kullanıcılar alınamadı: {e}"),
        }
    }
}

pub async fn server_member_ids(db: &PgPool, server_id: Uuid) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar("SELECT user_id FROM server_members WHERE server_id = $1")
        .bind(server_id)
        .fetch_all(db)
        .await
}
