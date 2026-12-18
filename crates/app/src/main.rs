mod api;

use dioxus::prelude::*;
use shared::Layout;

const MAIN_CSS: Asset = asset!("/assets/main.css");

fn main() {
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    // Şimdilik düzen sadece bu ekranda seçiliyor; 2. günden sonra
    // kullanıcı ayarlarından ve veritabanından gelecek.
    let mut layout = use_signal(Layout::default);
    let health = use_resource(api::health);

    rsx! {
        document::Stylesheet { href: MAIN_CSS }
        main { class: "splash layout-{layout().as_str()}",
            h1 { "Dediko" }
            p { class: "tagline", "Herkes alıştığı arayüzde, herkes aynı sohbette." }

            div { class: "layout-picker",
                for l in Layout::ALL {
                    button {
                        class: if layout() == l { "active" },
                        onclick: move |_| layout.set(l),
                        "{l.label()}"
                    }
                }
            }

            div { class: "health",
                match &*health.read() {
                    None => rsx! { span { "Sunucu kontrol ediliyor..." } },
                    Some(Ok(h)) => rsx! {
                        span { class: "ok", "Sunucu: {h.status} · sürüm {h.version}" }
                        span { class: if h.database { "ok" } else { "err" },
                            if h.database { "Veritabanı: bağlı" } else { "Veritabanı: bağlı değil" }
                        }
                    },
                    Some(Err(e)) => rsx! { span { class: "err", "Sunucuya ulaşılamadı: {e}" } },
                }
            }
        }
    }
}
