//! Sunucu oluşturma ve sunucuya katılma pencereleri.

use shared::t;
use shared::ts;
use dioxus::prelude::*;
use shared::CreateServer;

use crate::{
    Route, api,
    components::{ErrorBox, Glyph, Icon, Modal},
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
        Modal { title: cap(&t!("{0} oluştur", "create a {0}", w.base)), on_close,
            form { class: "stack", onsubmit: submit,
                p { class: "muted", {ts!("Arkadaşlarınla ya da ekibinle konuşacağınız yer. Adını ve ikonunu sonradan değiştirebilirsin.", "A place to talk with your friends or team. You can change its name and icon later.")} }
                label { {t!("{0} adı", "{0} name", cap(w.base))}
                    input { value: "{name}", autofocus: true, maxlength: 100, oninput: move |e| name.set(e.value()) }
                }
                ErrorBox { message: error() }
                button { class: "primary", r#type: "submit", {ts!("Oluştur", "Create")} }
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
            None => error.set(Some(ts!("Geçerli bir davet bağlantısı ya da kodu gir.", "Enter a valid invite link or code.").into())),
        }
    };

    rsx! {
        Modal { title: cap(&t!("{0} katıl", "join a {0}", w.dat)), on_close,
            form { class: "stack", onsubmit: submit,
                label { {ts!("Davet bağlantısı ya da kodu", "Invite link or code")}
                    input { value: "{input}", autofocus: true,
                        placeholder: "{api::APP_BASE}/invite/AbCd2345",
                        oninput: move |e| input.set(e.value()) }
                }
                ErrorBox { message: error() }
                button { class: "primary", r#type: "submit", {ts!("Devam", "Continue")} }
            }
            div { class: "discover-link",
                span { class: "muted", {t!("Davetin yok mu?", "No invite?")} }
                Link { class: "button", to: Route::DiscoverPage {}, onclick: move |_| on_close.call(()),
                    Icon { glyph: Glyph::Compass } {t!("Keşfet: herkese açık {0}", "Discover public {0}", w.plural)} }
            }
        }
    }
}
