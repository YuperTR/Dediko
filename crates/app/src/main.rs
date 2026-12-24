mod api;
mod components;
mod layouts;
mod pages;
mod realtime;
mod session;
mod store;

use shared::ts;
use dioxus::prelude::*;
use shared::{Density, Theme};
use uuid::Uuid;

use layouts::{HomeLayout, Shell, Ui};
use pages::{AdminPage, DiscoverPage, DmPage, FriendsPage, Home, InvitePage, Login, Register, ServerPage, ServerSettingsPage, Settings};
use session::{ReturnTo, Session, use_return_to, use_session};
use store::{Store, use_store};

const MAIN_CSS: Asset = asset!("/assets/main.css");
const SERVER_CSS: Asset = asset!("/assets/server.css");
const CHAT_CSS: Asset = asset!("/assets/chat.css");
const WORKSPACE_CSS: Asset = asset!("/assets/workspace.css");

#[derive(Routable, Clone, PartialEq, Debug)]
#[rustfmt::skip]
pub enum Route {
    // Bu gruptaki sayfalar giriş gerektirir.
    #[layout(RequireAuth)]
        // Sunucu şeridi olan ana kabuk
        #[layout(Shell)]
            // Sunucu dışı sayfalar: solda DM listesi
            #[layout(HomeLayout)]
                #[route("/")]
                Home {},
                #[route("/friends")]
                FriendsPage {},
                #[route("/dm/:id")]
                DmPage { id: Uuid },
            #[end_layout]
            #[route("/servers/:id")]
            ServerPage { id: Uuid },
            #[route("/servers/:id/channels/:channel")]
            ChannelPage { id: Uuid, channel: Uuid },
        #[end_layout]
        #[route("/servers/:id/settings")]
        ServerSettingsPage { id: Uuid },
        #[route("/settings")]
        Settings {},
        #[route("/admin")]
        AdminPage {},
        #[route("/discover")]
        DiscoverPage {},
        #[route("/invite/:code")]
        InvitePage { code: String },
    #[end_layout]
    #[route("/login")]
    Login {},
    #[route("/register")]
    Register {},
}

/// Kanal sayfası, sunucu sayfasının bir kanal seçilmiş halidir.
#[component]
fn ChannelPage(id: Uuid, channel: Uuid) -> Element {
    rsx! { pages::ServerPane { id, channel: Some(channel) } }
}

/// Seçili dil İngilizce mi? `t!` metinleri buradan okur; değişince ekrandaki
/// bütün metinler kendiliğinden yenilenir.
pub static ENGLISH: GlobalSignal<bool> = Signal::global(|| false);

fn main() {
    shared::i18n::set_source(|| *ENGLISH.read());
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    let session = use_context_provider(|| Signal::new(Session::Loading));
    use_context_provider(|| ReturnTo(Signal::new(None)));
    use_context_provider(|| Store::new(session));
    // Açılışta mevcut oturumu (çerez) sunucuya sor.
    use_future(move || session::refresh(session));

    // Çıkış yapınca son seçilen dil kalır.
    use_effect(move || {
        let english = session.read().me().map(|me| me.settings.locale == "en");
        if let Some(en) = english.filter(|en| *en != *ENGLISH.peek()) {
            *ENGLISH.write() = en;
        }
    });

    // Tema, düzen, yoğunluk ve yazı boyutu tüm sayfaya kök elemandan uygulanır.
    // `lang`, büyük harf dönüşümünde Türkçe kuralını (i → İ) uygular.
    let (class, font, lang) = match session.read().me() {
        Some(me) => {
            let s = &me.settings;
            // Yüksek kontrast koyu temanın üstüne kurulur; düzenlerin koyu kuralları da geçerli olur.
            let theme = match s.theme { Theme::Light => "light", Theme::Dark => "dark", Theme::Contrast => "dark theme-contrast" };
            let density = match s.density { Density::Compact => "compact", Density::Cozy => "cozy" };
            (
                format!("root theme-{theme} layout-{} {} density-{density}", s.layout.as_str(), Ui::of(s.layout).class()),
                s.font_scale * 100.0,
                s.locale.clone(),
            )
        }
        None => ("root theme-dark".to_string(), 100.0, if *ENGLISH.read() { "en" } else { "tr" }.to_string()),
    };

    rsx! {
        document::Stylesheet { href: MAIN_CSS }
        document::Stylesheet { href: SERVER_CSS }
        document::Stylesheet { href: CHAT_CSS }
        document::Stylesheet { href: WORKSPACE_CSS }
        div { class: "{class}", style: "font-size: {font}%;", lang: "{lang}",
            Router::<Route> {}
        }
    }
}

/// Giriş yapılmamışsa giriş ekranına yönlendirir; girişten sonra bu sayfaya dönülür.
#[component]
fn RequireAuth() -> Element {
    let session = use_session();
    let mut return_to = use_return_to();
    let store = use_store();
    let nav = navigator();
    let route = use_route::<Route>();

    // Bu sayfada daha önce giriş yapılmış mıydı? Kullanıcı kendisi çıkış yaptıysa
    // tekrar girişte ana sayfaya gidilir; giriş yapmadan korumalı bir sayfa
    // (ör. davet bağlantısı) açıldıysa girişten sonra o sayfaya dönülür.
    let mut was_logged_in = use_signal(|| false);
    use_effect(move || match *session.read() {
        Session::User(_) => was_logged_in.set(true),
        Session::Anonymous => {
            if !*was_logged_in.peek() {
                return_to.set(Some(route.clone()));
            }
            nav.replace(Route::Login {});
        }
        _ => {}
    });
    // Ayarlardan çıkınca dönülecek yeri hatırla.
    let mut last_route = store.last_route;
    let mut last_server = store.last_server;
    let current = use_route::<Route>();
    use_effect(use_reactive!(|current| {
        if let Route::ServerPage { id } | Route::ChannelPage { id, .. } = current {
            last_server.set(Some(id));
        }
        if !matches!(current, Route::Settings {} | Route::ServerSettingsPage { .. } | Route::InvitePage { .. }) {
            last_route.set(Some(current));
        }
    }));
    // Giriş yapılınca sunucuları, arkadaşları ve sohbetleri yükle.
    use_effect(move || {
        if matches!(*session.read(), Session::User(_)) {
            spawn(store.reload_lists());
        }
    });

    match &*session.read() {
        Session::User(_) => rsx! {
            // Klavyeyle gezenler için ilk Tab: doğrudan yazma kutusuna ya da sayfanın içeriğine atlar.
            button { class: "skip-link", r#type: "button",
                onclick: move |_| { document::eval("(document.querySelector('.composer textarea') || document.querySelector('main, .channel-view, .page'))?.focus()"); },
                {ts!("İçeriğe atla", "Skip to content")}
            }
            Realtime {}
            pages::Shortcuts {}
            pages::CallOverlay {}
            pages::rooms::VoiceBar {}
            Outlet::<Route> {}
        },
        Session::Error(msg) => rsx! {
            main { class: "splash",
                h1 { "Dediko" }
                p { class: "err", "{msg}" }
                button { onclick: move |_| { spawn(session::refresh(session)); }, {ts!("Tekrar dene", "Try again")} }
            }
        },
        _ => rsx! { main { class: "splash", h1 { "Dediko" } p { class: "muted", {ts!("Yükleniyor...", "Loading...")} } } },
    }
}

/// Giriş yapılmışken WebSocket bağlantısını açık tutar. Çıkışta bu bileşen
/// kaldırılır, görev iptal edilir ve bağlantı kapanır.
#[component]
fn Realtime() -> Element {
    let store = use_store();
    realtime::use_realtime(store);
    // Sekme arkadayken gelen mesajlar okunmuş sayılmaz.
    let mut visible = store.visible;
    use_future(move || async move {
        let mut eval = document::eval(
            "const send = () => dioxus.send(document.visibilityState === 'visible');
             document.addEventListener('visibilitychange', send); send(); await new Promise(() => {});",
        );
        while let Ok(v) = eval.recv::<bool>().await {
            visible.set(v);
        }
    });
    // Bildirime tıklanınca ilgili mesaja git.
    use_future(move || async move {
        let mut eval = document::eval(
            "removeEventListener('dediko-open', window.__dedikoOpen);
             window.__dedikoOpen = e => dioxus.send(e.detail); addEventListener('dediko-open', window.__dedikoOpen); await new Promise(() => {});",
        );
        while let Ok(place) = eval.recv::<(Option<Uuid>, Uuid, Uuid, Option<Uuid>)>().await {
            store.open_message(place.0, place.1, place.2, place.3);
        }
    });
    // Sekme başlığında okunmamış DM ve anma sayısı.
    use_effect(move || {
        let title = match store.unread_total() {
            0 => "Dediko".to_string(),
            n => format!("({n}) Dediko"),
        };
        document::document().set_title(title);
    });
    rsx! {}
}
