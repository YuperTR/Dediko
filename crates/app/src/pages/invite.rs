//! Davet bağlantısı sayfası: /invite/{kod}

use shared::t;
use shared::ts;
use dioxus::prelude::*;

use crate::{
    Route, api,
    components::{ErrorBox, ServerIcon},
    layouts::{cap, use_words},
    store::{Event, use_store},
};

#[component]
pub fn InvitePage(code: String) -> Element {
    let store = use_store();
    let nav = navigator();
    let w = use_words();
    let preview = use_resource(use_reactive!(|code| async move { api::invite_preview(&code).await }));
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);

    let content = match &*preview.read() {
        None => rsx! { p { class: "muted", {ts!("Davet kontrol ediliyor...", "Checking invite...")} } },
        Some(Err(e)) => rsx! {
            h1 { {ts!("Davet geçersiz", "Invalid invite")} }
            p { class: "muted", "{e.message}" }
            Link { class: "button", to: Route::Home {}, {ts!("Ana sayfaya dön", "Back to home")} }
        },
        Some(Ok(p)) => {
            let p = p.clone();
            let server_id = p.server.id;
            let code = p.code.clone();
            rsx! {
                ServerIcon { name: p.server.name.clone(), url: p.server.icon_url.clone(), size: 80 }
                p { class: "muted", {t!("Seni şu {0} davet ettiler:", "You've been invited to this {0}:", w.dat)} }
                h1 { "{p.server.name}" }
                p { class: "muted", {t!("{0} üye", "{0} members", p.member_count)} }
                ErrorBox { message: error() }
                if p.already_member {
                    Link { class: "button primary", to: Route::ServerPage { id: server_id }, {t!("Zaten üyesin, {0} git", "Already a member, go to {0}", w.dat)} }
                } else {
                    button { class: "primary", disabled: busy(),
                        onclick: move |_| {
                            let code = code.clone();
                            busy.set(true);
                            spawn(async move {
                                match api::accept_invite(&code).await {
                                    Ok(server) => {
                                        store.apply(Event::ServerAdded(server.summary()));
                                        nav.replace(Route::ServerPage { id: server.id });
                                    }
                                    Err(e) => error.set(Some(e.message)),
                                }
                                busy.set(false);
                            });
                        },
                        if busy() { {ts!("Katılınıyor...", "Joining...")} } else { {cap(&t!("{0} katıl", "join a {0}", w.dat))} }
                    }
                }
            }
        }
    };

    rsx! {
        main { class: "auth-page",
            div { class: "auth-card invite-card", {content} }
        }
    }
}
