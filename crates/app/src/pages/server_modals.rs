//! Sunucu oluşturma ve sunucuya katılma pencereleri.

use dioxus::prelude::*;
use shared::CreateServer;

use crate::{
    Route, api,
    components::{ErrorBox, Modal},
    layouts::{cap, use_words},
    session::use_session,
    store::{Event, use_store},
};

#[component]
pub fn CreateServerModal(on_close: EventHandler<()>) -> Element {
    let session = use_session();
    let store = use_store();
    let nav = navigator();
    let w = use_words();
    let default_name = session.read().me().map(|m| format!("{} {}", m.name(), w.own)).unwrap_or_default();
    let mut name = use_signal(|| default_name);
    let mut error = use_signal(|| None::<String>);

    let submit = move |evt: FormEvent| {
        evt.prevent_default();
        spawn(async move {
            match api::create_server(&CreateServer { name: name() }).await {
                Ok(server) => {
                    store.apply(Event::ServerAdded(server.summary()));
                    on_close.call(());
                    nav.push(Route::ServerPage { id: server.id });
                }
                Err(e) => error.set(Some(e.message)),
            }
        });
    };

    rsx! {
        Modal { title: "{cap(w.base)} oluştur", on_close,
            form { class: "stack", onsubmit: submit,
                p { class: "muted", "Arkadaşlarınla ya da ekibinle konuşacağınız yer. Adını ve ikonunu sonradan değiştirebilirsin." }
                label { "{cap(w.base)} adı"
                    input { value: "{name}", autofocus: true, maxlength: 100, oninput: move |e| name.set(e.value()) }
                }
                ErrorBox { message: error() }
                button { class: "primary", r#type: "submit", "Oluştur" }
            }
        }
    }
}

#[component]
pub fn JoinServerModal(on_close: EventHandler<()>) -> Element {
    let nav = navigator();
    let w = use_words();
    let mut input = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);

    let submit = move |evt: FormEvent| {
        evt.prevent_default();
        match api::parse_invite(&input()) {
            Some(code) => {
                on_close.call(());
                nav.push(Route::InvitePage { code });
            }
            None => error.set(Some("Geçerli bir davet bağlantısı ya da kodu gir.".into())),
        }
    };

    rsx! {
        Modal { title: "{cap(w.dat)} katıl", on_close,
            form { class: "stack", onsubmit: submit,
                label { "Davet bağlantısı ya da kodu"
                    input { value: "{input}", autofocus: true,
                        placeholder: "{api::APP_BASE}/invite/AbCd2345",
                        oninput: move |e| input.set(e.value()) }
                }
                ErrorBox { message: error() }
                button { class: "primary", r#type: "submit", "Devam" }
            }
        }
    }
}
