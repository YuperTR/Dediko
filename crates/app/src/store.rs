//! Uygulamanın merkezi verisi. Sunucudan bir kez yüklenir, sonra
//! WebSocket olaylarıyla (realtime.rs) güncel tutulur. Tüm düzenler
//! (6-8. günler) aynı store'u okur; sadece görünüm değişir.

use std::collections::{HashMap, HashSet};

use dioxus::{core::spawn_forever, prelude::*};
use shared::{
    AROUND_PAGE, Attachment, Channel, Conversation, MESSAGE_PAGE, Member, Message, MessageQuery, NotifyLevel, Perm, Permissions, PublicUser, RelationKind,
    Relationship, SendMessage, ServerDetail, ServerEvent, ServerSummary, Standing, Status, Unread, t,
};
use uuid::Uuid;

use crate::{Route, api, session::Session};

pub use shared::ServerEvent as Event;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Connection {
    /// İlk bağlantı kuruluyor.
    Connecting,
    Online,
    /// Bağlantı koptu, yeniden deneniyor.
    Reconnecting,
}

/// Gönderilmiş ama henüz sunucudan onay gelmemiş mesaj.
#[derive(Debug, Clone, PartialEq)]
pub struct PendingMessage {
    pub nonce: Uuid,
    pub request: SendMessage,
    pub files: Vec<Attachment>,
    /// Gönderilemediyse nedeni.
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChannelMessages {
    /// Eskiden yeniye sıralı.
    pub items: Vec<Message>,
    /// Daha eski mesaj var mı?
    pub has_more: bool,
    pub loading_older: bool,
    /// Eski bir mesajın çevresi açıldı; arada henüz yüklenmemiş daha yeni mesajlar var.
    pub has_newer: bool,
}

impl ChannelMessages {
    /// Mesajı (tekrar etmeden, sırasını koruyarak) ekler.
    fn insert(&mut self, message: Message) {
        if self.items.iter().any(|m| m.id == message.id) {
            return;
        }
        let pos = self.items.partition_point(|m| m.id < message.id);
        self.items.insert(pos, message);
    }
}

/// Mesajların yazıldığı yer: kanalın (ya da sohbetin) kendisi veya bir yanıt dizisi.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    pub channel: Uuid,
    /// Dizinin ilk mesajı.
    pub thread: Option<Uuid>,
}

impl Spot {
    pub fn of(message: &Message) -> Self {
        Spot { channel: message.channel_id, thread: message.thread_id }
    }

    /// `messages` ve `pending` içindeki anahtarı.
    pub fn key(self) -> Uuid {
        self.thread.unwrap_or(self.channel)
    }

    fn query(self) -> MessageQuery {
        MessageQuery { thread: self.thread, ..Default::default() }
    }
}

/// Yandan açılan paneldeki sekme.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PanelTab {
    Search,
    Pins,
    Files,
    Saved,
    /// Takip ettiğim yanıt dizileri.
    Threads,
    /// Bu kanal ya da sohbetteki yanıt dizisi.
    Thread { channel: Uuid, root: Uuid },
}

/// Bir sunucudaki yetkilerim. Düğmeleri göstermek için; asıl kontrol sunucudadır.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rights {
    permissions: Permissions,
    pub is_owner: bool,
}

impl Rights {
    pub fn can(self, p: Perm) -> bool {
        self.permissions.has(p)
    }

    pub fn contains(self, p: Permissions) -> bool {
        self.permissions.contains(p)
    }

    /// Üyeler üzerinde yapabileceği bir şey var mı?
    pub fn manages_members(self) -> bool {
        [Perm::ManageRoles, Perm::KickMembers, Perm::BanMembers, Perm::MuteMembers].iter().any(|p| self.can(*p))
    }

    /// Ayarlarda ayrılmaktan başka yapabileceği bir şey var mı?
    pub fn has_settings(self) -> bool {
        self.can(Perm::ManageServer) || self.manages_members()
    }
}

#[derive(Clone, Copy)]
pub struct Store {
    pub session: Signal<Session>,
    pub servers: Signal<Vec<ServerSummary>>,
    pub servers_loaded: Signal<bool>,
    pub details: Signal<HashMap<Uuid, ServerDetail>>,
    pub members: Signal<HashMap<Uuid, Vec<Member>>>,
    /// Arkadaşlar, istekler ve engellenenler; ada göre sıralı.
    pub relations: Signal<Vec<Relationship>>,
    /// DM'ler; son yazışılan en üstte.
    pub conversations: Signal<Vec<Conversation>>,
    social_loaded: Signal<bool>,
    /// Kanal ya da sohbet id → mesajlar.
    pub messages: Signal<HashMap<Uuid, ChannelMessages>>,
    /// Kanal id → gönderilmeyi bekleyen mesajlar. Önbellekten ayrı tutulur:
    /// bağlantı yeniden kurulunca önbellek boşaltılsa da kaybolmasınlar.
    pub pending: Signal<HashMap<Uuid, Vec<PendingMessage>>>,
    /// Yüklenemeyen sunucular: sunucu id → hata mesajı.
    pub errors: Signal<HashMap<Uuid, String>>,
    /// `Unread::key()` (kanal, sohbet ya da dizi) → okunmamışlar. Hepsi okunduysa kayıt yoktur.
    pub unread: Signal<HashMap<Uuid, Unread>>,
    unread_loaded: Signal<bool>,
    /// Şu an ekranda olan ve en altı görünen yerler (kanal ve yanındaki dizi):
    /// gelen mesaj hemen okunmuş sayılır.
    pub viewing: Signal<HashSet<Uuid>>,
    /// Tarayıcı sekmesi görünür mü?
    pub visible: Signal<bool>,
    pub connection: Signal<Connection>,
    /// Kaydettiğim mesajlar; en son kaydedilen önce.
    pub saved: Signal<Vec<Message>>,
    /// Sunucu, kanal ya da sohbet id → ayrı bildirim tercihi.
    notify: Signal<HashMap<Uuid, NotifyLevel>>,
    /// `Spot::key()` → yazmakta olanlar ve göstergenin kalkacağı zaman.
    typing: Signal<HashMap<Uuid, Vec<(Uuid, i64)>>>,
    /// Sohbet id → kişi → son okuduğu mesaj (okundu bilgisi).
    reads: Signal<HashMap<Uuid, HashMap<Uuid, Uuid>>>,
    /// Arama, sabitlenenler vb. paneli açıksa sekmesi.
    pub panel: Signal<Option<PanelTab>>,
    /// Gidilecek mesaj: (kanal ya da sohbet, mesaj). Açık olan sohbet alıp kaydırır.
    pub jump: Signal<Option<(Uuid, Uuid)>>,
    /// Katlanmış kategoriler ve üye listesinin açık olup olmadığı (sayfa yenilenene kadar).
    pub collapsed: Signal<HashSet<Uuid>>,
    pub show_members: Signal<bool>,
    /// En son açılan sunucu (Çalışma alanı düzeni DM'deyken de onu gösterir).
    pub last_server: Signal<Option<Uuid>>,
    /// Ayarlardan çıkınca dönülecek sayfa.
    pub last_route: Signal<Option<Route>>,
    /// Şu an yüklenen şeyler (aynı isteği iki kez atmamak için).
    inflight: Signal<HashSet<Uuid>>,
}

impl Store {
    pub fn new(session: Signal<Session>) -> Self {
        Self {
            session,
            servers: Signal::new(Vec::new()),
            servers_loaded: Signal::new(false),
            details: Signal::new(HashMap::new()),
            members: Signal::new(HashMap::new()),
            relations: Signal::new(Vec::new()),
            conversations: Signal::new(Vec::new()),
            social_loaded: Signal::new(false),
            messages: Signal::new(HashMap::new()),
            pending: Signal::new(HashMap::new()),
            errors: Signal::new(HashMap::new()),
            unread: Signal::new(HashMap::new()),
            unread_loaded: Signal::new(false),
            viewing: Signal::new(HashSet::new()),
            visible: Signal::new(true),
            connection: Signal::new(Connection::Connecting),
            saved: Signal::new(Vec::new()),
            notify: Signal::new(HashMap::new()),
            typing: Signal::new(HashMap::new()),
            reads: Signal::new(HashMap::new()),
            panel: Signal::new(None),
            jump: Signal::new(None),
            collapsed: Signal::new(HashSet::new()),
            show_members: Signal::new(true),
            last_server: Signal::new(None),
            last_route: Signal::new(None),
            inflight: Signal::new(HashSet::new()),
        }
    }

    /// Çıkışta her şeyi unut.
    pub fn clear(mut self) {
        crate::pages::reset_call();
        crate::pages::rooms::reset();
        self.servers.set(Vec::new());
        self.pending.set(HashMap::new());
        self.servers_loaded.set(false);
        self.relations.set(Vec::new());
        self.conversations.set(Vec::new());
        self.social_loaded.set(false);
        self.saved.set(Vec::new());
        self.notify.set(HashMap::new());
        self.typing.set(HashMap::new());
        self.reads.set(HashMap::new());
        self.panel.set(None);
        self.jump.set(None);
        self.last_server.set(None);
        self.last_route.set(None);
        self.invalidate();
    }

    /// Önbelleği boşaltır; açık ekranlar verilerini yeniden yükler.
    /// Bağlantı koptuğu sürede kaçırılan olaylar böylece telafi edilir.
    fn invalidate(mut self) {
        self.details.set(HashMap::new());
        self.members.set(HashMap::new());
        self.messages.set(HashMap::new());
        self.errors.set(HashMap::new());
        self.unread.set(HashMap::new());
        self.unread_loaded.set(false);
        self.inflight.set(HashSet::new());
    }

    fn start(mut self, key: Uuid) -> bool {
        self.inflight.write().insert(key)
    }

    fn finish(mut self, key: Uuid) {
        self.inflight.write().remove(&key);
    }

    pub async fn reload_servers(mut self) {
        if let Ok(list) = api::servers().await {
            self.servers.set(list);
            self.servers_loaded.set(true);
        }
    }

    async fn reload_unread(mut self) {
        let me = self.my_id();
        let Ok(list) = api::unread().await else { return };
        if self.my_id() != me {
            return;
        }
        let mut map = self.unread.write();
        for u in list {
            // İstek sürerken WebSocket'ten daha yeni mesaj geldiyse onu ezme.
            if map.get(&u.key()).is_none_or(|old| old.last_id <= u.last_id) {
                map.insert(u.key(), u);
            }
        }
        drop(map);
        self.unread_loaded.set(true);
    }

    pub fn unread_loaded(self) -> bool {
        *self.unread_loaded.read()
    }

    /// Bir kanal, sohbet ya da dizideki (okunmamış, anma) sayısı.
    pub fn unread_in(self, key: Uuid) -> (i64, i64) {
        self.unread.read().get(&key).map_or((0, 0), |u| {
            // Sohbetler satırında sayı görünmeye devam eder, toplama girmez.
            let hide = u.server_id.is_some() && self.is_muted(u);
            (if hide { 0 } else { u.count }, u.mentions)
        })
    }

    /// Bir sunucudaki toplam (okunmamış, anma) sayısı.
    pub fn unread_in_server(self, server_id: Uuid) -> (i64, i64) {
        self.sum_unread(|u| u.thread.is_none() && u.server_id == Some(server_id))
    }

    /// DM'lerdeki toplam okunmamış mesaj.
    pub fn unread_dms(self) -> i64 {
        self.sum_unread(|u| u.thread.is_none() && u.server_id.is_none()).0
    }

    /// Takip ettiğim dizilerdeki okunmamış yanıtlar. Sessize alınmış yerde sadece anmalar.
    pub fn unread_threads(self) -> i64 {
        self.unread.read().values().filter(|u| u.thread.is_some()).map(|u| if self.is_muted(u) { u.mentions } else { u.count }).sum()
    }

    fn sum_unread(self, f: impl Fn(&Unread) -> bool) -> (i64, i64) {
        self.unread.read().values().filter(|u| f(u)).fold((0, 0), |(c, m), u| (c + if self.is_muted(u) { 0 } else { u.count }, m + u.mentions))
    }

    /// Beni ilgilendiren okunmamışlar: DM'ler, anıldığım mesajlar ve takip ettiğim diziler.
    pub fn unread_total(self) -> i64 {
        self.unread_dms() + self.sum_unread(|u| u.thread.is_none() && u.server_id.is_some()).1 + self.unread_threads()
    }

    /// Buradaki her şey okundu; `last`: görülen son mesaj.
    pub fn mark_read(self, spot: Spot, last: Uuid) {
        self.clear_unread(spot.key());
        spawn_forever(async move {
            let _ = api::mark_read(spot.channel, spot.thread, last).await;
        });
    }

    fn clear_unread(mut self, key: Uuid) {
        if self.unread.peek().contains_key(&key) {
            self.unread.write().remove(&key);
        }
    }

    fn count_unread(mut self, message: &Message, me: Uuid) {
        let mentioned = message.mentions(me) as i64;
        let mut map = self.unread.write();
        let u = map.entry(Spot::of(message).key()).or_insert_with(|| Unread {
            channel_id: message.channel_id,
            thread: message.thread_id,
            server_id: message.server_id,
            count: 0,
            mentions: 0,
            first_id: message.id,
            last_id: Uuid::nil(),
        });
        // Aynı mesaj iki kez gelirse bir kez say.
        if u.last_id < message.id {
            u.last_id = message.id;
            u.count += 1;
            u.mentions += mentioned;
        }
    }

    /// Sunucu listesi, arkadaşlar ve sohbetler: girişte ve her yeniden bağlanışta.
    pub async fn reload_lists(mut self) {
        let before: HashSet<Uuid> = self.conversations.peek().iter().map(|c| c.id).collect();
        let social = async move {
            if let (Ok(relations), Ok(conversations)) = futures_join(api::relationships(), api::conversations()).await {
                self.relations.set(relations);
                // Bağlantı yokken çıkarıldığım gruplar gitsin; istek sürerken
                // WebSocket'ten gelenleri ezme.
                self.conversations.write().retain(|c| !before.contains(&c.id) || conversations.iter().any(|n| n.id == c.id));
                for c in conversations {
                    self.upsert_conversation(c);
                }
                self.social_loaded.set(true);
            }
        };
        futures::join!(self.reload_servers(), social, self.reload_unread(), self.reload_saved(), self.reload_notify());
    }

    async fn reload_saved(mut self) {
        let me = self.my_id();
        if let Ok(list) = api::bookmarks().await {
            if self.my_id() == me {
                self.saved.set(list);
            }
        }
    }

    async fn reload_notify(mut self) {
        let me = self.my_id();
        if let Ok(list) = api::notifications().await {
            if self.my_id() == me {
                self.notify.set(list.into_iter().map(|n| (n.target_id, n.level)).collect());
            }
        }
    }

    /// Buraya özel bildirim tercihi.
    pub fn notify_override(self, target: Uuid) -> Option<NotifyLevel> {
        self.notify.read().get(&target).copied()
    }

    /// Geçerli tercih: kanal, yoksa sunucu, yoksa genel ayar.
    pub fn notify_level(self, channel_id: Uuid, server_id: Option<Uuid>) -> NotifyLevel {
        self.notify_override(channel_id)
            .or_else(|| self.notify_override(server_id?))
            .unwrap_or_else(|| self.session.read().me().map_or(NotifyLevel::All, |m| m.settings.notify_level))
    }

    /// Sessize alınan yer okunmamış sayısıyla dikkat çekmez; anmalar yine görünür.
    fn is_muted(self, u: &Unread) -> bool {
        let map = self.notify.read();
        let own = map.get(&u.channel_id).or_else(|| map.get(&u.server_id?));
        own == Some(&NotifyLevel::None)
    }

    /// Yeni mesaj için tarayıcı bildirimi. İzin verilmemişse hiçbir şey olmaz.
    fn notify_message(self, message: &Message, me: Uuid) {
        let dnd = self.session.peek().me().is_none_or(|m| m.status == Status::Dnd);
        let direct = self.conversations.peek().iter().any(|c| c.id == message.channel_id && c.peer().is_some());
        let wanted = match self.notify_level(message.channel_id, message.server_id) {
            NotifyLevel::All => true,
            NotifyLevel::Mentions => direct || message.mentions(me),
            NotifyLevel::None => false,
        };
        if dnd || !wanted {
            return;
        }
        let name = message.author.name();
        let thread = if message.thread_id.is_some() { t!("yanıt dizisi, ", "thread, ") } else { String::new() };
        let title = match message.server_id {
            Some(id) => {
                // Kanal adı henüz bilinmiyorsa bir sonraki bildirimde yazar.
                self.ensure_server(id);
                let details = self.details.peek();
                let channel = details.get(&id).and_then(|d| d.channels.iter().find(|c| c.id == message.channel_id)).map(|c| c.name.clone());
                let server = self.servers.peek().iter().find(|s| s.id == id).map(|s| s.name.clone()).unwrap_or_default();
                match channel {
                    Some(c) => format!("{name} ({thread}#{c}, {server})"),
                    None => format!("{name} ({thread}{server})"),
                }
            }
            None if direct && message.thread_id.is_some() => t!("{name} (yanıt dizisi)", "{name} (thread)"),
            None if direct => name.to_string(),
            None => {
                let group = self.conversations.peek().iter().find(|c| c.id == message.channel_id).map(|c| c.title()).unwrap_or_default();
                format!("{name} ({thread}{group})")
            }
        };
        show_notification(&title, &message.summary(), message.id, &(message.server_id, message.channel_id, message.id, message.thread_id));
    }

    /// Şu an burada yazanlar.
    pub fn typing_in(self, spot: Spot) -> Vec<Uuid> {
        self.typing.read().get(&spot.key()).map(|l| l.iter().map(|(id, _)| *id).collect()).unwrap_or_default()
    }

    fn set_typing(mut self, key: Uuid, user_id: Uuid) {
        const SHOW_MS: i64 = 6000;
        let until = chrono::Utc::now().timestamp_millis() + SHOW_MS;
        let mut map = self.typing.write();
        let list = map.entry(key).or_default();
        list.retain(|(id, _)| *id != user_id);
        list.push((user_id, until));
        drop(map);
        spawn_forever(async move {
            #[cfg(target_arch = "wasm32")]
            gloo_timers::future::TimeoutFuture::new(SHOW_MS as u32 + 50).await;
            // Bu arada yenisi geldiyse onun zamanlayıcısı kaldırır.
            let old = self.typing.peek().get(&key).is_some_and(|l| l.contains(&(user_id, until)));
            if old {
                self.stop_typing(key, user_id);
            }
        });
    }

    fn stop_typing(mut self, key: Uuid, user_id: Uuid) {
        let shown = self.typing.peek().get(&key).is_some_and(|l| l.iter().any(|(id, _)| *id == user_id));
        if shown {
            if let Some(l) = self.typing.write().get_mut(&key) {
                l.retain(|(id, _)| *id != user_id);
            }
        }
    }

    /// Bu mesajı okuduğunu bildiğim kişiler (sadece DM ve gruplarda).
    pub fn readers(self, channel_id: Uuid, message_id: Uuid) -> Vec<Uuid> {
        self.reads.read().get(&channel_id).map(|m| m.iter().filter(|(_, last)| **last >= message_id).map(|(u, _)| *u).collect()).unwrap_or_default()
    }

    pub async fn load_reads(mut self, channel_id: Uuid) {
        if let Ok(list) = api::reads(channel_id).await {
            self.reads.write().insert(channel_id, list.into_iter().map(|r| (r.user_id, r.message_id)).collect());
        }
    }

    pub fn forget_reads(mut self) {
        self.reads.set(HashMap::new());
    }

    pub fn is_saved(self, message_id: Uuid) -> bool {
        self.saved.read().iter().any(|m| m.id == message_id)
    }

    pub fn social_loaded(self) -> bool {
        *self.social_loaded.read()
    }

    /// Son açılan sunucu; yoksa (ya da artık üye değilsek) listedeki ilk sunucu.
    pub fn current_server(self) -> Option<Uuid> {
        let servers = self.servers.read();
        let last = *self.last_server.read();
        servers.iter().find(|s| Some(s.id) == last).or(servers.first()).map(|s| s.id)
    }

    /// Bu kullanıcıyla ilişkim (arkadaş, istek, engel); yoksa `None`.
    pub fn relation(self, user_id: Uuid) -> Option<RelationKind> {
        self.relations.read().iter().find(|r| r.user.id == user_id).map(|r| r.kind)
    }

    /// Cevap bekleyen arkadaşlık istekleri.
    pub fn incoming_count(self) -> usize {
        self.relations.read().iter().filter(|r| r.kind == RelationKind::Incoming).count()
    }

    /// Benim (ya da başka bir üyenin) sunucudaki rolleri ve susturması.
    pub fn standing(self, server_id: Uuid, user_id: Uuid) -> Option<Standing> {
        self.members.read().get(&server_id)?.iter().find(|m| m.user.id == user_id).map(|m| m.standing.clone())
    }

    pub fn my_standing(self, server_id: Uuid) -> Option<Standing> {
        let me = self.session.read().me().map(|m| m.id)?;
        self.standing(server_id, me)
    }

    pub fn rights(self, server_id: Uuid) -> Rights {
        let Some(standing) = self.my_standing(server_id) else { return Rights::default() };
        let details = self.details.read();
        let Some(d) = details.get(&server_id) else { return Rights::default() };
        Rights { permissions: standing.permissions(&d.roles, chrono::Utc::now()), is_owner: standing.is_owner }
    }

    /// Bir kanaldaki izinlerim.
    pub fn channel_permissions(self, channel: &Channel) -> Permissions {
        let Some(standing) = self.my_standing(channel.server_id) else { return Permissions::NONE };
        let details = self.details.read();
        details.get(&channel.server_id).map_or(Permissions::NONE, |d| standing.in_channel(&d.roles, channel, chrono::Utc::now()))
    }

    /// Üyenin adının rolünden gelen rengi; `style`'a yazılacak haliyle.
    pub fn role_style(self, server_id: Option<Uuid>, user_id: Uuid) -> Option<String> {
        let server_id = server_id?;
        let standing = self.standing(server_id, user_id)?;
        let details = self.details.read();
        standing.color(&details.get(&server_id)?.roles).map(|c| format!("--role: {c};"))
    }

    /// Zaman aşımım bitince yazma kutusu kendiliğinden geri gelsin.
    fn wait_for_timeout(mut self, server_id: Uuid) {
        let Some(until) = self.my_id().and_then(|me| {
            self.members.peek().get(&server_id)?.iter().find(|m| m.user.id == me)?.standing.timeout_until
        }) else {
            return;
        };
        spawn_forever(async move {
            let left = (until - chrono::Utc::now()).num_milliseconds().clamp(0, 20 * 24 * 3_600_000) as u32;
            #[cfg(target_arch = "wasm32")]
            gloo_timers::future::TimeoutFuture::new(left + 500).await;
            #[cfg(not(target_arch = "wasm32"))]
            let _ = left;
            let me = self.my_id();
            if let Some(m) = self.members.write().get_mut(&server_id).and_then(|l| l.iter_mut().find(|m| Some(m.user.id) == me)) {
                if m.standing.timeout_until == Some(until) && until <= chrono::Utc::now() {
                    m.standing.timeout_until = None;
                }
            }
        });
    }

    fn upsert_conversation(mut self, mut c: Conversation) {
        let mut list = self.conversations.write();
        if let Some(i) = list.iter().position(|x| x.id == c.id) {
            let old = list.remove(i);
            // Geç gelen yanıt, daha yeni son mesajı ezmesin.
            if old.last_message.as_ref().map(|m| m.id) > c.last_message.as_ref().map(|m| m.id) {
                c.last_message = old.last_message;
            }
        }
        list.push(c);
        sort_conversations(&mut list);
    }

    /// Yeni mesaj: yüklenmiş sohbete ekle, DM listesinde üste taşı, okunmamışı say.
    fn add_message(mut self, message: Message) {
        // Dizideki yanıt kanalın listesini, okunmamışını ve son mesajını etkilemez.
        // Dizinin okunmamışı `ThreadActivity` ile gelir.
        if let Some(root) = message.thread_id {
            self.stop_typing(root, message.author.id);
            if Some(message.author.id) == self.my_id() {
                self.clear_unread(root);
            }
            return self.keep_message(message);
        }
        if let Some(me) = self.my_id() {
            if message.author.id == me {
                // Sunucu, yazdığım yeri okunmuş sayar.
                self.clear_unread(message.channel_id);
            } else {
                self.receive(&message, me);
            }
            self.stop_typing(message.channel_id, message.author.id);
            // Yazan kişi önceki her şeyi okumuş demektir.
            let known = self.reads.peek().get(&message.channel_id).is_some_and(|r| r.contains_key(&message.author.id));
            if known {
                self.reads.write().entry(message.channel_id).or_default().insert(message.author.id, message.id);
            }
        }
        let is_dm = self.conversations.peek().iter().any(|c| c.id == message.channel_id);
        if is_dm {
            let mut list = self.conversations.write();
            if let Some(c) = list.iter_mut().find(|c| c.id == message.channel_id) {
                if c.last_message.as_ref().is_none_or(|m| m.id < message.id) {
                    c.last_message = Some(message.clone());
                }
            }
            sort_conversations(&mut list);
        }
        self.keep_message(message);
    }

    /// Başkasından yeni mesaj: o yere bakıyorsam okundu, değilse okunmamış say ve bildir.
    fn receive(self, message: &Message, me: Uuid) {
        let spot = Spot::of(message);
        if self.viewing.peek().contains(&spot.key()) {
            self.mark_read(spot, message.id);
        } else {
            self.count_unread(message, me);
            self.notify_message(message, me);
        }
    }

    /// Mesajı bulunduğu listeye ekler. Liste yüklenmemişse gerek yok; açılınca zaten gelir.
    fn keep_message(mut self, message: Message) {
        let key = Spot::of(&message).key();
        let mine = Some(message.author.id) == self.my_id();
        let mut map = self.messages.write();
        match map.get_mut(&key) {
            // Araya boşluk girmesin: eski mesajlara bakarken yeni gelen eklenmez.
            // Kendim yazdıysam en yeni mesajlara dönülür.
            Some(e) if e.has_newer => {
                if mine {
                    map.remove(&key);
                }
            }
            Some(e) => e.insert(message),
            None => {}
        }
    }

    /// Yüklenmiş bir mesajı değiştirir. Dizinin ilk mesajı hem kanalda hem dizide durur.
    fn with_message(mut self, message_id: Uuid, f: impl Fn(&mut Message)) {
        if self.saved.peek().iter().any(|m| m.id == message_id) {
            self.saved.write().iter_mut().filter(|m| m.id == message_id).for_each(&f);
        }
        for e in self.messages.write().values_mut() {
            e.items.iter_mut().filter(|m| m.id == message_id).for_each(&f);
        }
    }

    /// Verilen mesaja yazılmış yanıtların alıntısını günceller.
    fn with_replies(mut self, target: Uuid, f: impl Fn(&mut shared::Reply)) {
        for e in self.messages.write().values_mut() {
            e.items.iter_mut().filter_map(|m| m.reply.as_mut()).filter(|r| r.id == target).for_each(&f);
        }
    }

    /// Silinen mesajın kayıtlılardaki, alıntılardaki ve sohbet listesindeki izlerini kaldırır.
    fn forget_message(mut self, channel_id: Uuid, message_id: Uuid) {
        if self.saved.peek().iter().any(|m| m.id == message_id) {
            self.saved.write().retain(|m| m.id != message_id);
        }
        self.with_replies(message_id, |r| {
            r.author = None;
            r.summary.clear();
        });
        // Önceki mesaj, hemen ardından gelen ConversationUpdated ile dolar.
        if let Some(c) = self.conversations.write().iter_mut().find(|c| c.id == channel_id) {
            if c.last_message.as_ref().is_some_and(|m| m.id == message_id) {
                c.last_message = None;
            }
        }
        // Silinen mesaj buradaki ya da dizilerindeki okunmamışlardan biri olabilir; sayıyı sunucudan al.
        let counted = |u: &Unread| u.channel_id == channel_id && u.first_id <= message_id;
        if self.unread.peek().values().any(counted) {
            self.unread.write().retain(|_, u| !counted(u));
            spawn_forever(self.reload_unread());
        }
    }

    /// Kullanıcının göründüğü her yerde (üyeler, arkadaşlar, DM'ler) bilgisini değiştirir.
    fn with_user(mut self, user_id: Uuid, f: impl Fn(&mut PublicUser)) {
        for list in self.members.write().values_mut() {
            list.iter_mut().filter(|m| m.user.id == user_id).for_each(|m| f(&mut m.user));
        }
        // İstek ve engellerde çevrimiçi bilgisi tutulmaz.
        self.relations
            .write()
            .iter_mut()
            .filter(|r| r.user.id == user_id && r.kind == RelationKind::Friend)
            .for_each(|r| f(&mut r.user));
        for c in self.conversations.write().iter_mut() {
            c.members.iter_mut().filter(|u| u.id == user_id).for_each(&f);
        }
    }

    /// Yükleme sürerken çıkış yapılıp başka hesapla girilirse eski sonucu atmak için.
    fn my_id(self) -> Option<Uuid> {
        self.session.peek().me().map(|m| m.id)
    }

    // Aşağıdaki istekler `spawn_forever` ile başlar: `spawn` isteği, başlatan
    // ekran kapanınca iptal eder; `inflight` kaydı kalır ve veri bir daha yüklenmezdi.

    /// Sunucu yapısı ve üyeleri önbellekte yoksa yükler.
    pub fn ensure_server(mut self, id: Uuid) {
        if self.details.peek().contains_key(&id) || self.errors.peek().contains_key(&id) || !self.start(id) {
            return;
        }
        let me = self.my_id();
        spawn_forever(async move {
            let result = futures_join(api::server(id), api::members(id)).await;
            if self.my_id() != me {
                return;
            }
            match result {
                (Ok(detail), Ok(members)) => {
                    self.details.write().insert(id, detail);
                    self.members.write().insert(id, members);
                    self.wait_for_timeout(id);
                }
                (Err(e), _) | (_, Err(e)) => {
                    self.errors.write().insert(id, e.message);
                }
            }
            self.finish(id);
        });
    }

    /// Kanalın son mesajları önbellekte yoksa yükler.
    pub fn ensure_messages(mut self, spot: Spot) {
        if self.messages.peek().contains_key(&spot.key()) || !self.start(spot.key()) {
            return;
        }
        let me = self.my_id();
        spawn_forever(async move {
            let result = api::messages(spot.channel, &spot.query()).await;
            if self.my_id() != me {
                return;
            }
            if let Ok(items) = result {
                let has_more = items.len() as i64 == MESSAGE_PAGE;
                let mut entry = ChannelMessages { has_more, ..Default::default() };
                for m in items {
                    entry.insert(m);
                }
                // Yüklenirken WebSocket'ten gelmiş olanları kaybetme.
                let existing = self.messages.peek().get(&spot.key()).cloned().unwrap_or_default();
                if !existing.has_newer {
                    for m in existing.items {
                        entry.insert(m);
                    }
                    self.messages.write().insert(spot.key(), entry);
                }
            }
            self.finish(spot.key());
        });
    }

    /// Daha eski bir sayfa yükler.
    pub fn load_older(mut self, spot: Spot) {
        let before = {
            let map = self.messages.peek();
            let Some(entry) = map.get(&spot.key()) else { return };
            if !entry.has_more || entry.loading_older {
                return;
            }
            entry.items.first().map(|m| m.id)
        };
        if let Some(e) = self.messages.write().get_mut(&spot.key()) {
            e.loading_older = true;
        }
        spawn_forever(async move {
            let result = api::messages(spot.channel, &MessageQuery { before, ..spot.query() }).await;
            if let Some(e) = self.messages.write().get_mut(&spot.key()) {
                e.loading_older = false;
                if let Ok(items) = result {
                    e.has_more = items.len() as i64 == MESSAGE_PAGE;
                    for m in items {
                        e.insert(m);
                    }
                }
            }
        });
    }

    /// Bir mesajı çevresiyle yükler; listede başka yerdeki mesajların yerini alır.
    pub async fn load_around(mut self, spot: Spot, message_id: Uuid) -> Result<(), String> {
        let query = MessageQuery { around: Some(message_id), ..spot.query() };
        let items = api::messages(spot.channel, &query).await.map_err(|e| e.message)?;
        let before = items.iter().filter(|m| m.id < message_id).count() as i64;
        let after = items.iter().filter(|m| m.id > message_id).count() as i64;
        let mut entry = ChannelMessages { has_more: before == AROUND_PAGE, has_newer: after == AROUND_PAGE, ..Default::default() };
        let last = items.last().map(|m| m.id);
        items.into_iter().for_each(|m| entry.insert(m));
        let mut map = self.messages.write();
        if !entry.has_newer {
            // Yüklenirken WebSocket'ten gelenler.
            let newer = map.get(&spot.key()).map(|e| e.items.clone()).unwrap_or_default();
            newer.into_iter().filter(|m| Some(m.id) > last).for_each(|m| entry.insert(m));
        }
        map.insert(spot.key(), entry);
        Ok(())
    }

    /// Eski bir mesaja gidildikten sonra, sonraki sayfa.
    pub async fn load_newer(mut self, spot: Spot) {
        let after = self.messages.peek().get(&spot.key()).and_then(|e| e.items.last().map(|m| m.id));
        let Ok(items) = api::messages(spot.channel, &MessageQuery { after, ..spot.query() }).await else { return };
        if let Some(e) = self.messages.write().get_mut(&spot.key()) {
            e.has_newer = items.len() as i64 == MESSAGE_PAGE;
            items.into_iter().for_each(|m| e.insert(m));
        }
    }

    /// Listeyi boşaltır; açık sohbet en yeni mesajları yeniden yükler.
    pub fn show_latest(mut self, spot: Spot) {
        self.messages.write().remove(&spot.key());
    }

    /// Mesajı (gerekirse başka bir kanalda) açar.
    pub fn go_to(self, message: &Message) {
        self.open_message(message.server_id, message.channel_id, message.id, message.thread_id);
    }

    pub fn open_thread(mut self, channel: Uuid, root: Uuid) {
        self.panel.set(Some(PanelTab::Thread { channel, root }));
    }

    /// `thread`: mesaj bir yanıt dizisindeyse ilk mesajı; dizi de açılır.
    pub fn open_message(mut self, server_id: Option<Uuid>, channel_id: Uuid, message_id: Uuid, thread: Option<Uuid>) {
        // Arama bildiriminde mesaj yoktur; sadece sohbet açılır.
        if !message_id.is_nil() {
            self.jump.set(Some((thread.unwrap_or(channel_id), message_id)));
        }
        if let Some(root) = thread {
            self.open_thread(channel_id, root);
        }
        let nav = navigator();
        match server_id {
            Some(id) => nav.push(Route::ChannelPage { id, channel: channel_id }),
            None => nav.push(Route::DmPage { id: channel_id }),
        };
    }

    /// Mesaj gönderir. Onay gelene kadar "gönderiliyor" olarak görünür.
    pub fn send_message(self, spot: Spot, content: String, reply_to: Option<Uuid>, files: Vec<Attachment>) {
        let nonce = new_id();
        let request = SendMessage { content, nonce: Some(nonce), reply_to, thread: spot.thread, attachments: files.iter().map(|f| f.id).collect(), poll: None, sticker: None };
        self.queue(spot, request, files);
    }

    /// Hazır çıkartma gönderir; o da onay gelene kadar "gönderiliyor" görünür.
    pub fn send_sticker(self, spot: Spot, reply_to: Option<Uuid>, sticker: String) {
        let request = SendMessage { content: String::new(), nonce: Some(new_id()), reply_to, thread: spot.thread, attachments: vec![], poll: None, sticker: Some(sticker) };
        self.queue(spot, request, vec![]);
    }

    fn queue(mut self, spot: Spot, request: SendMessage, files: Vec<Attachment>) {
        let nonce = request.nonce.unwrap_or_else(new_id);
        self.pending
            .write()
            .entry(spot.key())
            .or_default()
            .push(PendingMessage { nonce, request: request.clone(), files, error: None });
        self.deliver(spot, nonce, request);
    }

    /// Başarısız olan mesajı tekrar dener (aynı nonce ile, çift kayıt olmaz).
    pub fn retry_message(mut self, spot: Spot, nonce: Uuid) {
        let request = {
            let mut map = self.pending.write();
            let Some(p) = map.get_mut(&spot.key()).and_then(|list| list.iter_mut().find(|p| p.nonce == nonce)) else {
                return;
            };
            p.error = None;
            p.request.clone()
        };
        self.deliver(spot, nonce, request);
    }

    pub fn discard_message(mut self, spot: Spot, nonce: Uuid) {
        if let Some(list) = self.pending.write().get_mut(&spot.key()) {
            list.retain(|p| p.nonce != nonce);
        }
    }

    fn deliver(mut self, spot: Spot, nonce: Uuid, request: SendMessage) {
        spawn_forever(async move {
            let result = api::send_message(spot.channel, &request).await;
            let mut pending = self.pending.write();
            let list = pending.entry(spot.key()).or_default();
            match result {
                Ok(message) => {
                    list.retain(|p| p.nonce != nonce);
                    drop(pending);
                    self.add_message(message);
                }
                Err(e) => {
                    if let Some(p) = list.iter_mut().find(|p| p.nonce == nonce) {
                        // Ağ hatasının ayrıntısı kullanıcıya bir şey söylemez.
                        p.error = Some(if e.code == "network" { t!("Gönderilemedi.", "Couldn't send.") } else { e.message });
                    }
                }
            }
        });
    }

    /// Bir WebSocket olayını yerel veriye uygular.
    /// Hem WebSocket olayları hem de kendi isteklerimizin sonuçları buradan geçer
    /// (bağlantı kopukken de kendi yaptığımız değişiklik ekrana yansısın diye).
    /// Bu yüzden her olay iki kez gelse de sorun çıkarmayacak şekilde uygulanır.
    pub fn apply(mut self, event: ServerEvent) {
        let mut session = self.session;
        match event {
            ServerEvent::Ready { me, conn } => {
                session.set(Session::User(me));
                crate::pages::rooms::on_ready(conn);
                self.invalidate();
                spawn(self.reload_lists());
                self.connection.set(Connection::Online);
            }
            ServerEvent::MeUpdated(me) => session.set(Session::User(me)),

            ServerEvent::MessageCreated(message) => self.add_message(message),
            ServerEvent::ThreadActivity(message) => {
                if let Some(me) = self.my_id() {
                    self.receive(&message, me);
                }
            }
            ServerEvent::MessageUpdated(message) => {
                if message.deleted {
                    self.forget_message(message.channel_id, message.id);
                    return self.with_message(message.id, |m| *m = message.clone());
                }
                let channel_id = message.channel_id;
                self.with_replies(message.id, |r| r.summary = message.summary());
                if let Some(c) = self.conversations.write().iter_mut().find(|c| c.id == channel_id) {
                    if c.last_message.as_ref().is_some_and(|m| m.id == message.id) {
                        c.last_message = Some(message.clone());
                    }
                }
                self.with_message(message.id, |m| *m = message.clone());
            }
            ServerEvent::MessageDeleted { channel_id, message_id } => {
                {
                    let mut map = self.messages.write();
                    map.remove(&message_id); // altındaki dizi
                    map.values_mut().for_each(|e| e.items.retain(|m| m.id != message_id));
                }
                if matches!(*self.panel.peek(), Some(PanelTab::Thread { root, .. }) if root == message_id) {
                    self.panel.set(None);
                }
                self.forget_message(channel_id, message_id);
            }
            ServerEvent::ThreadUpdated { message_id, thread, .. } => self.with_message(message_id, |m| m.thread = thread.clone()),
            ServerEvent::ReactionsUpdated { message_id, reactions, .. } => {
                self.with_message(message_id, |m| m.reactions = reactions.clone());
            }
            ServerEvent::PollUpdated { message_id, poll, .. } => {
                self.with_message(message_id, |m| m.poll = Some(poll.clone()));
            }
            ServerEvent::BookmarkUpdated { message_id, saved } => {
                let known = self.saved.peek().iter().any(|m| m.id == message_id);
                if known && !saved {
                    self.saved.write().retain(|m| m.id != message_id);
                } else if saved && !known {
                    spawn_forever(self.reload_saved());
                }
            }
            ServerEvent::Typing { channel_id, thread, user_id } => self.set_typing(Spot { channel: channel_id, thread }.key(), user_id),
            ServerEvent::ReadReceipt { channel_id, user_id, message_id } => {
                let mut reads = self.reads.write();
                let last = reads.entry(channel_id).or_default().entry(user_id).or_insert(message_id);
                *last = (*last).max(message_id);
            }
            ServerEvent::NotifyUpdated { target_id, level } => {
                let mut map = self.notify.write();
                match level {
                    Some(level) => map.insert(target_id, level),
                    None => map.remove(&target_id),
                };
            }
            ServerEvent::Call { conversation_id, from, message } => crate::pages::on_call_signal(self, conversation_id, from, message),
            ServerEvent::VoiceState(room) => crate::pages::rooms::on_state(room),
            ServerEvent::VoiceSignal { room, from, signal } => crate::pages::rooms::on_signal(room, from, signal),
            ServerEvent::ReadUpdated { channel_id, thread, message_id } => {
                let key = Spot { channel: channel_id, thread }.key();
                if self.unread.peek().get(&key).is_some_and(|u| u.last_id <= message_id) {
                    self.unread.write().remove(&key);
                }
            }

            ServerEvent::RelationUpdated(rel) => {
                let mut list = self.relations.write();
                list.retain(|r| r.user.id != rel.user.id);
                list.push(rel);
                list.sort_by_key(|r| r.user.name().to_lowercase());
            }
            ServerEvent::RelationRemoved { user_id } => self.relations.write().retain(|r| r.user.id != user_id),
            ServerEvent::ConversationUpdated(c) => self.upsert_conversation(c),
            ServerEvent::ConversationRemoved { conversation_id } => {
                crate::pages::rooms::room_gone(|room, _| room == conversation_id);
                self.conversations.write().retain(|c| c.id != conversation_id);
                self.messages.write().remove(&conversation_id);
                self.unread.write().retain(|_, u| u.channel_id != conversation_id);
            }

            ServerEvent::PresenceUpdated { user_id, presence, custom_status } => {
                self.with_user(user_id, |u| {
                    u.presence = presence;
                    u.custom_status = custom_status.clone();
                });
            }
            ServerEvent::UserUpdated(user) => {
                self.with_user(user.id, |u| *u = user.clone());
                // Eski mesajlardaki yazar adı ve avatarı da güncellensin.
                for e in self.messages.write().values_mut() {
                    for m in e.items.iter_mut().filter(|m| m.author.id == user.id) {
                        m.author.display_name = user.display_name.clone();
                        m.author.avatar_url = user.avatar_url.clone();
                    }
                    let repliers = e.items.iter_mut().filter_map(|m| m.thread.as_mut()).flat_map(|t| &mut t.people);
                    for a in repliers.filter(|a| a.id == user.id) {
                        a.display_name = user.display_name.clone();
                        a.avatar_url = user.avatar_url.clone();
                    }
                    let quoted = e.items.iter_mut().filter_map(|m| m.reply.as_mut()?.author.as_mut());
                    for a in quoted.filter(|a| a.id == user.id) {
                        a.display_name = user.display_name.clone();
                    }
                }
            }

            ServerEvent::ServerAdded(s) => {
                let mut list = self.servers.write();
                if !list.iter().any(|x| x.id == s.id) {
                    list.push(s);
                }
            }
            ServerEvent::ServerUpdated(s) => {
                if let Some(x) = self.servers.write().iter_mut().find(|x| x.id == s.id) {
                    *x = s.clone();
                }
                if let Some(d) = self.details.write().get_mut(&s.id) {
                    d.name = s.name;
                    d.icon_url = s.icon_url;
                }
            }
            ServerEvent::ServerRemoved { server_id } => {
                crate::pages::rooms::room_gone(|_, server| server == Some(server_id));
                self.servers.write().retain(|s| s.id != server_id);
                self.details.write().remove(&server_id);
                self.members.write().remove(&server_id);
                self.unread.write().retain(|_, u| u.server_id != Some(server_id));
            }

            ServerEvent::CategoryCreated(c) => self.with_detail(c.server_id, |d| {
                if !d.categories.iter().any(|x| x.id == c.id) {
                    d.categories.push(c);
                    d.categories.sort_by_key(|c| c.position);
                }
            }),
            ServerEvent::CategoryUpdated(c) => self.with_detail(c.server_id, |d| {
                if let Some(x) = d.categories.iter_mut().find(|x| x.id == c.id) {
                    *x = c;
                }
                d.categories.sort_by_key(|c| c.position);
            }),
            ServerEvent::CategoryDeleted { server_id, category_id } => self.with_detail(server_id, |d| {
                d.categories.retain(|c| c.id != category_id);
                for ch in d.channels.iter_mut().filter(|ch| ch.category_id == Some(category_id)) {
                    ch.category_id = None;
                }
            }),

            ServerEvent::ChannelCreated(c) => self.with_detail(c.server_id, |d| {
                if !d.channels.iter().any(|x| x.id == c.id) {
                    d.channels.push(c);
                    d.channels.sort_by_key(|c| c.position);
                }
            }),
            ServerEvent::ChannelUpdated(c) => self.with_detail(c.server_id, |d| {
                if let Some(x) = d.channels.iter_mut().find(|x| x.id == c.id) {
                    *x = c;
                }
                d.channels.sort_by_key(|c| c.position);
            }),
            ServerEvent::ChannelDeleted { server_id, channel_id } => {
                crate::pages::rooms::room_gone(|room, _| room == channel_id);
                self.with_detail(server_id, |d| d.channels.retain(|c| c.id != channel_id));
                self.messages.write().remove(&channel_id);
                self.unread.write().retain(|_, u| u.channel_id != channel_id);
            }

            ServerEvent::ChannelsSynced { server_id, channels } => {
                let old: HashSet<Uuid> =
                    self.details.peek().get(&server_id).map(|d| d.channels.iter().map(|c| c.id).collect()).unwrap_or_default();
                let new: HashSet<Uuid> = channels.iter().map(|c| c.id).collect();
                self.with_detail(server_id, |d| d.channels = channels);
                // Artık göremediğim kanallardan bir şey kalmasın.
                self.messages.write().retain(|id, _| !old.contains(id) || new.contains(id));
                self.unread.write().retain(|_, u| u.server_id != Some(server_id) || new.contains(&u.channel_id));
                if !new.is_subset(&old) {
                    spawn_forever(self.reload_unread());
                }
            }
            ServerEvent::RolesUpdated { server_id, roles } => {
                if let Some(list) = self.members.write().get_mut(&server_id) {
                    for m in list {
                        m.standing.roles.retain(|id| roles.iter().any(|r| r.id == *id));
                    }
                }
                self.with_detail(server_id, |d| d.roles = roles);
            }
            ServerEvent::MemberUpdated { server_id, member } => {
                let is_me = Some(member.user.id) == self.my_id();
                if let Some(m) = self.members.write().get_mut(&server_id).and_then(|l| l.iter_mut().find(|m| m.user.id == member.user.id)) {
                    *m = member;
                }
                if is_me {
                    self.wait_for_timeout(server_id);
                }
            }
            ServerEvent::MemberJoined { server_id, member } => {
                let count = self.members.write().get_mut(&server_id).map(|list| {
                    if !list.iter().any(|m| m.user.id == member.user.id) {
                        list.push(member);
                        list.sort_by_key(|m| m.name().to_lowercase());
                    }
                    list.len() as i64
                });
                if let Some(count) = count {
                    self.with_detail(server_id, |d| d.member_count = count);
                }
            }
            ServerEvent::MemberLeft { server_id, user_id } => {
                let count = self.members.write().get_mut(&server_id).map(|list| {
                    list.retain(|m| m.user.id != user_id);
                    list.len() as i64
                });
                if let Some(count) = count {
                    self.with_detail(server_id, |d| d.member_count = count);
                }
            }
        }
    }

    fn with_detail(mut self, server_id: Uuid, f: impl FnOnce(&mut ServerDetail)) {
        if let Some(d) = self.details.write().get_mut(&server_id) {
            f(d);
        }
    }
}

fn sort_conversations(list: &mut [Conversation]) {
    list.sort_by_key(|c| std::cmp::Reverse(c.last_message.as_ref().map(|m| m.id)));
}

/// Bildirimler bu tarayıcıda açıldıysa (`pages/notifications.rs`) gösterir.
/// Aynı mesajın bildirimi, birden çok sekme açık olsa da bir kez görünür (`tag`).
pub fn show_notification(title: &str, body: &str, tag: Uuid, open: &(Option<Uuid>, Uuid, Uuid, Option<Uuid>)) {
    let data = serde_json::json!([title, body, tag, open]);
    document::eval(&format!(
        "const [title, body, tag, open] = {data};
         if (!('Notification' in window) || localStorage.getItem('dediko-notify') !== 'on' || Notification.permission !== 'granted') return;
         const n = new Notification(title, {{ body, tag }});
         n.onclick = () => {{ window.focus(); dispatchEvent(new CustomEvent('dediko-open', {{ detail: open }})); n.close(); }};"
    ));
}

pub fn use_store() -> Store {
    use_context()
}

/// İki isteği aynı anda başlatıp ikisini de bekler.
async fn futures_join<A, B>(a: impl std::future::Future<Output = A>, b: impl std::future::Future<Output = B>) -> (A, B) {
    futures::join!(a, b)
}

/// Mesaj nonce'u için benzersiz 128 bit. Gizli olması gerekmiyor, sadece
/// çakışmaması yeterli: zaman + rastgele.
pub fn new_id() -> Uuid {
    Uuid::from_u128(js_random_u128())
}

fn js_random_u128() -> u128 {
    #[cfg(target_arch = "wasm32")]
    let (time, r1, r2) = (js_sys::Date::now(), js_sys::Math::random(), js_sys::Math::random());
    #[cfg(not(target_arch = "wasm32"))]
    let (time, r1, r2) = {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        (t.as_millis() as f64, t.subsec_nanos() as f64 / 1e9, 0.5)
    };
    ((time as u128) << 80) ^ (((r1 * u64::MAX as f64) as u128) << 16) ^ ((r2 * u16::MAX as f64) as u128)
}
