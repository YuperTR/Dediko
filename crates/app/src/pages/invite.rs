//! Davet bağlantısı sayfası: /invite/{kod}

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
        None => rsx! { p { class: "muted", "Davet kontrol ediliyor..." } },
        Some(Err(e)) => rsx! {
            h1 { "Davet geçersiz" }
            p { class: "muted", "{e.message}" }
            Link { class: "button", to: Route::Home {}, "Ana sayfaya dön" }
        },
        Some(Ok(p)) => {
            let p = p.clone();
            let server_id = p.server.id;
            let code = p.code.clone();
            rsx! {
                ServerIcon { name: p.server.name.clone(), url: p.server.icon_url.clone(), size: 80 }
                p { class: "muted", "Seni şu {w.dat} davet ettiler:" }
                h1 { "{p.server.name}" }
                p { class: "muted", "{p.member_count} üye" }
                ErrorBox { message: error() }
                if p.already_member {
                    Link { class: "button primary", to: Route::ServerPage { id: server_id }, "Zaten üyesin, {w.dat} git" }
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
                        if busy() { "Katılınıyor..." } else { "{cap(w.dat)} katıl" }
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
