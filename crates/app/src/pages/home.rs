//! Geçici ana ekran. 6-8. günlerde her düzenin kendi ana ekranıyla değişecek.

use dioxus::prelude::*;

use crate::{
    Route,
    components::{Avatar, presence_of},
    pages::settings::StatusPicker,
    session::use_session,
};

#[component]
pub fn Home() -> Element {
    let session = use_session();
    let Some(me) = session.read().me().cloned() else {
        return rsx! {};
    };

    rsx! {
        main { class: "page",
            header { class: "topbar",
                div { class: "brand", "Dediko" }
                Link { class: "button", to: Route::Settings {}, "Ayarlar" }
            }
            section { class: "card profile-card",
                Avatar { name: me.name().to_string(), url: me.avatar_url.clone(), size: 72,
                    presence: presence_of(me.status) }
                div {
                    h2 { "{me.name()}" }
                    p { class: "muted", "@{me.username}" }
                    if let Some(cs) = &me.custom_status { p { "{cs}" } }
                }
            }
            section { class: "card",
                h3 { "Durum" }
                StatusPicker {}
            }
            section { class: "card",
                p { "Seçili düzen: " strong { "{me.settings.layout.label()}" } }
                p { class: "muted",
                    "Sunucular, kanallar ve sohbet ekranları sonraki günlerde gelecek. "
                    "Düzeni Ayarlar > Görünüm'den değiştirebilirsin."
                }
            }
        }
    }
}
