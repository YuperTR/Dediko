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

use shared::ServerEvent;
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
}

impl Hub {
    /// Yeni bağlantıyı kaydeder. Kullanıcının ilk bağlantısıysa `first: true`.
    pub fn register(&self, user_id: Uuid, session_id: Uuid, outbox: Outbox) -> (u64, bool) {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let mut map = self.connections.lock().unwrap();
        let list = map.entry(user_id).or_default();
        list.push(Conn { id, session_id, outbox });
        (id, list.len() == 1)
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
