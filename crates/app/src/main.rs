mod api;
mod components;
mod pages;
mod session;

use dioxus::prelude::*;
use shared::{Density, Theme};

use pages::{Home, Login, Register, Settings};
use session::{Session, use_session};

const MAIN_CSS: Asset = asset!("/assets/main.css");

#[derive(Routable, Clone, PartialEq, Debug)]
#[rustfmt::skip]
pub enum Route {
    // Bu gruptaki sayfalar giriş gerektirir.
    #[layout(RequireAuth)]
        #[route("/")]
        Home {},
        #[route("/settings")]
        Settings {},
    #[end_layout]
    #[route("/login")]
    Login {},
    #[route("/register")]
    Register {},
}

fn main() {
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    let session = use_context_provider(|| Signal::new(Session::Loading));
    // Açılışta mevcut oturumu (çerez) sunucuya sor.
    use_future(move || session::refresh(session));

    // Tema, düzen, yoğunluk ve yazı boyutu tüm sayfaya kök elemandan uygulanır.
    let (class, font) = match session.read().me() {
        Some(me) => {
            let s = &me.settings;
            let theme = match s.theme { Theme::Light => "light", Theme::Dark => "dark" };
            let density = match s.density { Density::Compact => "compact", Density::Cozy => "cozy" };
            (format!("root theme-{theme} layout-{} density-{density}", s.layout.as_str()), s.font_scale * 100.0)
        }
        None => ("root theme-dark".to_string(), 100.0),
    };

    rsx! {
        document::Stylesheet { href: MAIN_CSS }
        div { class: "{class}", style: "font-size: {font}%;",
            Router::<Route> {}
        }
    }
}

/// Giriş yapılmamışsa giriş ekranına yönlendirir.
#[component]
fn RequireAuth() -> Element {
    let session = use_session();
    let nav = navigator();
    use_effect(move || {
        if matches!(*session.read(), Session::Anonymous) {
            nav.replace(Route::Login {});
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
