//! Üç düzen. Veri yükleme, yönlendirme ve pencereler `pages/` içinde bir kez
//! yazılır; buradaki bileşenler sadece seçili düzenin görünümünü çizer.
//!
//! Yeni bir ekran parçası düzene göre değişecekse aşağıya bir bileşen ekle ve
//! üç düzende de karşılığını ver; eksik kalanı derleyici söyler.

pub mod chat;
mod flat_message;
mod parts;
pub mod server;
mod words;
pub mod workspace;

use dioxus::prelude::*;
use shared::{Channel, Layout, Member, Message, ServerDetail};
use uuid::Uuid;

use crate::{components::Glyph, pages::{Dialog, SidePanel}, session::use_session, store::Rights};

use flat_message::FlatMessage;
pub use parts::{MemberGroups, RoleName, ServerMenu};
pub use words::{Words, cap, use_words};

/// Çizilen düzen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ui {
    Server,
    Chat,
    Workspace,
}

impl Ui {
    pub fn of(layout: Layout) -> Self {
        match layout {
            Layout::Server => Ui::Server,
            Layout::Chat => Ui::Chat,
            Layout::Workspace => Ui::Workspace,
        }
    }

    /// Kök elemandaki CSS sınıfı; düzenin stilleri bunun altındadır.
    pub fn class(self) -> &'static str {
        match self {
            Ui::Server => "ui-server",
            Ui::Chat => "ui-chat",
            Ui::Workspace => "ui-workspace",
        }
    }

    /// Sunucuya girince ilk kanal kendiliğinden açılsın mı? Sohbet düzeninde
    /// önce kanal listesi görünür (dar ekranda geri dönülebilsin diye).
    pub fn opens_first_channel(self) -> bool {
        match self {
            Ui::Server | Ui::Workspace => true,
            Ui::Chat => false,
        }
    }
}

pub fn use_ui() -> Ui {
    let session = use_session();
    let layout = session.read().me().map(|m| m.settings.layout).unwrap_or_default();
    Ui::of(layout)
}

/// Uygulamanın ana çerçevesi.
#[component]
pub fn Shell() -> Element {
    rsx! {
        match use_ui() {
            Ui::Server => rsx! { server::Shell {} },
            Ui::Chat => rsx! { chat::Shell {} },
            Ui::Workspace => rsx! { workspace::Shell {} },
        }
        SidePanel {}
    }
}

/// Sunucu dışı sayfaların (ana sayfa, arkadaşlar, DM) çerçevesi.
#[component]
pub fn HomeLayout() -> Element {
    match use_ui() {
        Ui::Server => rsx! { server::HomeLayout {} },
        Ui::Chat => rsx! { chat::HomeLayout {} },
        Ui::Workspace => rsx! { workspace::HomeLayout {} },
    }
}

/// Bir sunucunun içi. `active`: seçili kanal.
#[component]
pub fn ServerView(
    server: ServerDetail,
    members: Vec<Member>,
    active: Option<Channel>,
    rights: Rights,
    dialog: Signal<Option<Dialog>>,
) -> Element {
    match use_ui() {
        Ui::Server => rsx! { server::ServerView { server, members, active, rights, dialog } },
        Ui::Chat => rsx! { chat::ServerView { server, members, active, rights, dialog } },
        Ui::Workspace => rsx! { workspace::ServerView { server, members, active, rights, dialog } },
    }
}

/// Bir mesaj. `grouped`: öncekiyle aynı kişiden ve yakın zamanda.
/// `show_author`: birebir sohbette yanlış; kimin yazdığı zaten belli.
#[component]
pub fn MessageRow(message: Message, grouped: bool, mine: bool, show_author: bool) -> Element {
    match use_ui() {
        Ui::Server | Ui::Workspace => rsx! { FlatMessage { message, grouped, mine } },
        Ui::Chat => rsx! { chat::MessageRow { message, grouped, mine, show_author } },
    }
}

/// Ayarlardaki bir bölüm. Her düzen gösterebildiği kadarını kullanır.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsTab {
    pub label: String,
    pub detail: &'static str,
    pub glyph: Glyph,
}

impl SettingsTab {
    pub fn new(label: impl Into<String>, detail: &'static str, glyph: Glyph) -> Self {
        Self { label: label.into(), detail, glyph }
    }
}

/// Kullanıcı ve sunucu ayarlarının çerçevesi: solda bölümler, sağda içerik.
/// `hero`: kimin ya da neyin ayarları olduğu (avatar ve ad).
/// Seçili bölüm sayfada tutulur ki düzen değişince kaybolmasın.
#[component]
pub fn SettingsFrame(
    title: String,
    hero: Element,
    tabs: Vec<SettingsTab>,
    active: usize,
    on_select: EventHandler<usize>,
    on_close: EventHandler<()>,
    children: Element,
) -> Element {
    match use_ui() {
        Ui::Server => rsx! { server::SettingsFrame { title, tabs, active, on_select, on_close, {children} } },
        Ui::Chat => rsx! { chat::SettingsFrame { title, hero, tabs, active, on_select, on_close, {children} } },
        Ui::Workspace => rsx! { workspace::SettingsFrame { title, tabs, active, on_select, on_close, {children} } },
    }
}

fn channel_class(active: bool, unread: i64) -> &'static str {
    match (active, unread > 0) {
        (true, _) => "channel-item active",
        (false, true) => "channel-item unread",
        (false, false) => "channel-item",
    }
}

/// "message" ve koşulu doğru olan ek sınıflar.
fn message_class(extra: &[(bool, &str)]) -> String {
    let mut class = String::from("message");
    for (_, name) in extra.iter().filter(|(on, _)| *on) {
        class.push(' ');
        class.push_str(name);
    }
    class
}

/// `ServerPane`'in aktif kanalı kenar çubuğuna id olarak verilir.
fn channel_id(channel: &Option<Channel>) -> Option<Uuid> {
    channel.as_ref().map(|c| c.id)
}

/// Ekran telefon genişliğinde mi (düzenlerin tek panel gösterdiği genişlik)?
/// Bu tarayıcıda saklanan küçük bir ayar.
pub fn local_get(key: &str) -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        js_sys::eval(&format!("localStorage.getItem({key:?})")).ok().and_then(|v| v.as_string())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = key;
        None
    }
}

pub fn local_set(key: &str, value: &str) {
    #[cfg(target_arch = "wasm32")]
    let _ = js_sys::eval(&format!("localStorage.setItem({key:?}, {value:?})"));
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (key, value);
}

pub fn narrow_screen() -> bool {
    js_sys::eval("innerWidth <= 720").ok().and_then(|v| v.as_bool()).unwrap_or(false)
}
