//! Hiçbir sunucu seçili değilken görünen ana ekran.

use shared::t;
use shared::ts;
use dioxus::prelude::*;

use crate::{
    components::{Avatar, presence_of},
    layouts::{cap, use_words},
    pages::{CreateServerModal, JoinServerModal},
    session::{use_servers, use_session},
};

#[component]
pub fn Home() -> Element {
    let session = use_session();
    let servers = use_servers();
    let w = use_words();
    let mut show_create = use_signal(|| false);
    let mut show_join = use_signal(|| false);
    let Some(me) = session.read().me().cloned() else { return rsx! {} };

    rsx! {
        main { class: "page",
            section { class: "card profile-card",
                Avatar { name: me.name().to_string(), url: me.avatar_url.clone(), size: 72,
                    presence: presence_of(me.status) }
                div {
                    h2 { {t!("Merhaba, {0}", "Hello, {0}", me.name())} }
                    p { class: "muted", "@{me.username} · {me.settings.layout.label()}" }
                    if let Some(cs) = &me.custom_status { p { "{cs}" } }
                }
            }
            section { class: "card",
                h3 { "{cap(w.plural)}" }
                if servers.read().is_empty() {
                    p { class: "muted", {t!("Henüz bir {0} değilsin. Yeni bir {1} oluştur ya da bir davet bağlantısıyla katıl.", "You're not in a {0} yet. Create a {1} or join with an invite link.", w.loc, w.base)} }
                } else {
                    p { class: "muted", {t!("{0} {1}sın. Listeden birini seç.", "You're in {0} {1}(s). Pick one from the list.", servers.read().len(), w.loc)} }
                }
                div { class: "row",
                    button { class: "primary", onclick: move |_| show_create.set(true), {cap(&t!("{0} oluştur", "create a {0}", w.base))} }
                    button { onclick: move |_| show_join.set(true), {ts!("Davetle katıl", "Join with an invite")} }
                }
            }
        }
        if show_create() { CreateServerModal { on_close: move |_| show_create.set(false) } }
        if show_join() { JoinServerModal { on_close: move |_| show_join.set(false) } }
    }
}
