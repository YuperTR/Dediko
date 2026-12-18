//! Hiçbir sunucu seçili değilken görünen ana ekran.

use dioxus::prelude::*;

use crate::{
    components::{Avatar, presence_of},
    pages::{
        settings::StatusPicker,
        shell::{CreateServerModal, JoinServerModal},
    },
    session::{use_servers, use_session},
};

#[component]
pub fn Home() -> Element {
    let session = use_session();
    let servers = use_servers();
    let mut show_create = use_signal(|| false);
    let mut show_join = use_signal(|| false);
    let Some(me) = session.read().me().cloned() else { return rsx! {} };

    rsx! {
        main { class: "page",
            section { class: "card profile-card",
                Avatar { name: me.name().to_string(), url: me.avatar_url.clone(), size: 72,
                    presence: presence_of(me.status) }
                div {
                    h2 { "Merhaba, {me.name()}" }
                    p { class: "muted", "@{me.username} · {me.settings.layout.label()}" }
                    if let Some(cs) = &me.custom_status { p { "{cs}" } }
                }
            }
            section { class: "card",
                h3 { "Durum" }
                StatusPicker {}
            }
            section { class: "card",
                h3 { "Sunucular" }
                if servers.read().is_empty() {
                    p { class: "muted", "Henüz bir sunucuda değilsin. Yeni bir sunucu oluştur ya da bir davet bağlantısıyla katıl." }
                } else {
                    p { class: "muted", "{servers.read().len()} sunucudasın. Soldaki şeritten birini seç." }
                }
                div { class: "row",
                    button { class: "primary", onclick: move |_| show_create.set(true), "Sunucu oluştur" }
                    button { onclick: move |_| show_join.set(true), "Davetle katıl" }
                }
            }
        }
        if show_create() { CreateServerModal { on_close: move |_| show_create.set(false) } }
        if show_join() { JoinServerModal { on_close: move |_| show_join.set(false) } }
    }
}
