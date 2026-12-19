//! Ana kabuk: solda sunucu şeridi, sağda seçili sayfa.
//! 6-8. günlerde her düzen bu kabuğun kendi versiyonunu çizecek.

use dioxus::prelude::*;
use shared::CreateServer;

use crate::{
    Route, api,
    components::{Avatar, ErrorBox, Modal, ServerIcon, presence_of},
    session::{use_servers, use_session},
    store::{Connection, Event, use_store},
};

#[component]
pub fn Shell() -> Element {
    let session = use_session();
    let servers = use_servers();
    let store = use_store();
    let route = use_route::<Route>();
    let mut show_create = use_signal(|| false);
    let mut show_join = use_signal(|| false);
    let Some(me) = session.read().me().cloned() else { return rsx! {} };

    let active_server = match route {
        Route::ServerPage { id } | Route::ChannelPage { id, .. } => Some(id),
        _ => None,
    };

    rsx! {
        div { class: "shell",
            nav { class: "server-rail", aria_label: "Sunucular",
                Link { class: if active_server.is_none() { "rail-item active" } else { "rail-item" },
                    to: Route::Home {}, title: "Ana sayfa",
                    div { class: "rail-home", "D" }
                    if store.incoming_count() > 0 {
                        span { class: "badge rail-badge", title: "Bekleyen arkadaşlık isteği", "{store.incoming_count()}" }
                    }
                }
                div { class: "rail-separator" }
                for s in servers.read().iter().cloned() {
                    Link { key: "{s.id}",
                        class: if active_server == Some(s.id) { "rail-item active" } else { "rail-item" },
                        to: Route::ServerPage { id: s.id },
                        ServerIcon { name: s.name.clone(), url: s.icon_url.clone() }
                    }
                }
                button { class: "rail-action", title: "Sunucu oluştur", onclick: move |_| show_create.set(true), "+" }
                button { class: "rail-action", title: "Sunucuya katıl", onclick: move |_| show_join.set(true), "↪" }
                div { class: "rail-spacer" }
                Link { class: "rail-item", to: Route::Settings {}, title: "Ayarlar",
                    Avatar { name: me.name().to_string(), url: me.avatar_url.clone(), size: 40,
                        presence: presence_of(me.status) }
                }
            }
            div { class: "shell-content",
                if *store.connection.read() == Connection::Reconnecting {
                    div { class: "connection-banner", role: "status", "Bağlantı koptu, yeniden bağlanılıyor..." }
                }
                Outlet::<Route> {}
            }
        }
        if show_create() {
            CreateServerModal { on_close: move |_| show_create.set(false) }
        }
        if show_join() {
            JoinServerModal { on_close: move |_| show_join.set(false) }
        }
    }
}

#[component]
pub fn CreateServerModal(on_close: EventHandler<()>) -> Element {
    let session = use_session();
    let store = use_store();
    let nav = navigator();
    let default_name = session.read().me().map(|m| format!("{} sunucusu", m.name())).unwrap_or_default();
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
        Modal { title: "Sunucu oluştur", on_close,
            form { class: "stack", onsubmit: submit,
                p { class: "muted", "Sunucun arkadaşlarınla ya da ekibinle konuştuğun yer. Sonradan adını ve ikonunu değiştirebilirsin." }
                label { "Sunucu adı"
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
        Modal { title: "Sunucuya katıl", on_close,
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
