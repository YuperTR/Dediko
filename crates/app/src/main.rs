mod api;
mod components;
mod pages;
mod session;

use dioxus::prelude::*;
use shared::{Density, Theme};
use uuid::Uuid;

use pages::{Home, InvitePage, Login, Register, ServerPage, ServerSettingsPage, Settings, Shell};
use session::{ReturnTo, Servers, Session, use_return_to, use_session};

const MAIN_CSS: Asset = asset!("/assets/main.css");

#[derive(Routable, Clone, PartialEq, Debug)]
#[rustfmt::skip]
pub enum Route {
    // Bu gruptaki sayfalar giriş gerektirir.
    #[layout(RequireAuth)]
        // Sunucu şeridi olan ana kabuk
        #[layout(Shell)]
            #[route("/")]
            Home {},
            #[route("/servers/:id")]
            ServerPage { id: Uuid },
            #[route("/servers/:id/channels/:channel")]
            ChannelPage { id: Uuid, channel: Uuid },
        #[end_layout]
        #[route("/servers/:id/settings")]
        ServerSettingsPage { id: Uuid },
        #[route("/settings")]
        Settings {},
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

fn main() {
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    let session = use_context_provider(|| Signal::new(Session::Loading));
    use_context_provider(|| ReturnTo(Signal::new(None)));
    use_context_provider(|| Servers(Signal::new(Vec::new())));
    // Açılışta mevcut oturumu (çerez) sunucuya sor.
    use_future(move || session::refresh(session));

    // Tema, düzen, yoğunluk ve yazı boyutu tüm sayfaya kök elemandan uygulanır.
    // `lang`, büyük harf dönüşümünde Türkçe kuralını (i → İ) uygular.
    let (class, font, lang) = match session.read().me() {
        Some(me) => {
            let s = &me.settings;
            let theme = match s.theme { Theme::Light => "light", Theme::Dark => "dark" };
            let density = match s.density { Density::Compact => "compact", Density::Cozy => "cozy" };
            (
                format!("root theme-{theme} layout-{} density-{density}", s.layout.as_str()),
                s.font_scale * 100.0,
                s.locale.clone(),
            )
        }
        None => ("root theme-dark".to_string(), 100.0, "tr".to_string()),
    };

    rsx! {
        document::Stylesheet { href: MAIN_CSS }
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
    let servers = session::use_servers();
    let nav = navigator();
    let route = use_route::<Route>();

    use_effect(move || {
        if matches!(*session.read(), Session::Anonymous) {
            return_to.set(Some(route.clone()));
            nav.replace(Route::Login {});
        }
    });
    // Giriş yapılınca sunucu listesini yükle.
    use_effect(move || {
        if matches!(*session.read(), Session::User(_)) {
            spawn(session::reload_servers(servers));
        }
    });

    match &*session.read() {
        Session::User(_) => rsx! { Outlet::<Route> {} },
        Session::Error(msg) => rsx! {
            main { class: "splash",
                h1 { "Dediko" }
                p { class: "err", "{msg}" }
                button { onclick: move |_| { spawn(session::refresh(session)); }, "Tekrar dene" }
            }
        },
        _ => rsx! { main { class: "splash", h1 { "Dediko" } p { class: "muted", "Yükleniyor..." } } },
    }
}
