//! Üç düzen. Veri yükleme, yönlendirme ve pencereler `pages/` içinde bir kez
//! yazılır; buradaki bileşenler sadece seçili düzenin görünümünü çizer.
//!
//! Yeni düzen eklerken (7-8. günler): klasörünü oluştur, `Ui`'a ekle,
//! aşağıdaki `match`'lerde karşılığını ver. Derleyici eksik ekranı söyler.

pub mod server;

use dioxus::prelude::*;
use shared::{Channel, Layout, Member, ServerDetail};
use uuid::Uuid;

use crate::{pages::Dialog, session::use_session};

/// Çizimi hazır olan düzenler.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ui {
    Server,
}

impl Ui {
    pub fn of(layout: Layout) -> Self {
        match layout {
            Layout::Server => Ui::Server,
            // Kendi tasarımları gelene kadar Sunucu düzeniyle çizilir (7. ve 8. gün).
            Layout::Chat | Layout::Workspace => Ui::Server,
        }
    }

    /// Kök elemandaki CSS sınıfı; düzenin stilleri bunun altındadır.
    pub fn class(self) -> &'static str {
        match self {
            Ui::Server => "ui-server",
        }
    }
}

fn use_ui() -> Ui {
    let session = use_session();
    let layout = session.read().me().map(|m| m.settings.layout).unwrap_or_default();
    Ui::of(layout)
}

/// Uygulamanın ana çerçevesi.
#[component]
pub fn Shell() -> Element {
    match use_ui() {
        Ui::Server => rsx! { server::Shell {} },
    }
}

/// Sunucu dışı sayfaların (ana sayfa, arkadaşlar, DM) çerçevesi.
#[component]
pub fn HomeLayout() -> Element {
    match use_ui() {
        Ui::Server => rsx! { server::HomeLayout {} },
    }
}

/// Bir sunucunun içi. `active`: seçili kanal.
#[component]
pub fn ServerView(
    server: ServerDetail,
    members: Vec<Member>,
    active: Option<Channel>,
    is_owner: bool,
    dialog: Signal<Option<Dialog>>,
) -> Element {
    match use_ui() {
        Ui::Server => rsx! { server::ServerView { server, members, active, is_owner, dialog } },
    }
}

/// Kullanıcı ve sunucu ayarlarının çerçevesi: solda bölümler, sağda içerik.
/// Seçili bölüm sayfada tutulur ki düzen değişince kaybolmasın.
#[component]
pub fn SettingsFrame(
    title: String,
    tabs: Vec<&'static str>,
    active: usize,
    on_select: EventHandler<usize>,
    on_close: EventHandler<()>,
    children: Element,
) -> Element {
    match use_ui() {
        Ui::Server => rsx! { server::SettingsFrame { title, tabs, active, on_select, on_close, {children} } },
    }
}

/// `ServerPane`'in aktif kanalı kenar çubuğuna id olarak verilir.
fn channel_id(channel: &Option<Channel>) -> Option<Uuid> {
    channel.as_ref().map(|c| c.id)
}
