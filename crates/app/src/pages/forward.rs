//! Mesajı başka kanal ve sohbetlere iletme penceresi.

use shared::t;
use shared::ts;
use dioxus::prelude::*;
use shared::{ChannelKind, FORWARD_MAX, Message, Perm, RelationKind, can_write, search_key};
use uuid::Uuid;

use super::{chat::Chat, server::channel_glyph};
use crate::{
    api,
    components::{Avatar, ErrorBox, Icon, Modal},
    store::{Event, use_store},
};

#[component]
pub fn ForwardModal(message: Message, on_close: EventHandler<()>) -> Element {
    let store = use_store();
    let chat = use_context::<Chat>();
    let mut query = use_signal(String::new);
    let mut chosen = use_signal(Vec::<Uuid>::new);
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    // Kanal listesi için bütün sunucular yüklü olmalı.
    use_effect(move || {
        for s in store.servers.read().iter() {
            store.ensure_server(s.id);
        }
    });

    let q = search_key(query.read().trim());
    let matches = |name: &str| q.is_empty() || search_key(name).contains(&q);
    let needs_files = !message.attachments.is_empty();
    let people: Vec<_> = store
        .conversations
        .read()
        .iter()
        .filter(|c| matches(&c.title()) && c.peer().is_none_or(|p| store.relation(p.id) != Some(RelationKind::Blocked)))
        .map(|c| (c.id, c.title(), c.peer().and_then(|p| p.avatar_url.clone())))
        .collect();
    let channels: Vec<_> = store
        .servers
        .read()
        .iter()
        .filter_map(|s| store.details.read().get(&s.id).cloned())
        .flat_map(|d| {
            let name = d.name.clone();
            d.channels.into_iter().map(move |c| (c, name.clone()))
        })
        .filter(|(c, server)| {
            let p = store.channel_permissions(c);
            c.kind != ChannelKind::Voice
                && can_write(p, c.kind)
                && (!needs_files || p.has(Perm::AttachFiles))
                && (matches(&c.name) || matches(server))
        })
        .collect();

    let mut toggle = move |id: Uuid| {
        let mut list = chosen.write();
        match list.iter().position(|x| *x == id) {
            Some(i) => {
                list.remove(i);
            }
            None => list.push(id),
        }
    };
    let full = chosen.read().len() >= FORWARD_MAX;
    let id = message.id;
    let send = move |_| async move {
        busy.set(true);
        match api::forward(id, chosen()).await {
            Ok(list) => {
                let n = list.len();
                list.into_iter().for_each(|m| store.apply(Event::MessageCreated(m)));
                chat.notify(t!("Mesaj {n} yere iletildi.", "Message forwarded to {n} place(s)."));
                on_close.call(());
            }
            Err(e) => {
                error.set(Some(e.message));
                busy.set(false);
            }
        }
    };

    rsx! {
        Modal { title: ts!("Mesajı ilet", "Forward message"), on_close,
            div { class: "stack",
                blockquote { class: "delete-preview", strong { "{message.author.name()}" } p { "{message.summary()}" } }
                input { r#type: "search", value: "{query}", autofocus: true, placeholder: ts!("Kişi, grup ya da kanal ara", "Search people, groups or channels"), aria_label: ts!("Kişi, grup ya da kanal ara", "Search people, groups or channels"),
                    oninput: move |e| query.set(e.value()) }
                div { class: "pick-list", role: "group", aria_label: ts!("Nereye", "Where to"),
                    for (id, title, url) in people {
                        label { key: "{id}", class: "pick-row",
                            input { r#type: "checkbox", checked: chosen.read().contains(&id), disabled: full && !chosen.read().contains(&id), onchange: move |_| toggle(id) }
                            Avatar { name: title.clone(), url, size: 28 }
                            span { class: "ellipsis", "{title}" }
                        }
                    }
                    for (c, server) in channels {
                        label { key: "{c.id}", class: "pick-row",
                            input { r#type: "checkbox", checked: chosen.read().contains(&c.id), disabled: full && !chosen.read().contains(&c.id), onchange: move |_| toggle(c.id) }
                            Icon { glyph: channel_glyph(c.kind) }
                            span { class: "ellipsis", "{c.name} " small { class: "muted", "{server}" } }
                        }
                    }
                }
                ErrorBox { message: error() }
                button { class: "primary", disabled: busy() || chosen.read().is_empty(), onclick: send,
                    if chosen.read().is_empty() { {ts!("İlet", "Forward")} } else { {t!("{0} yere ilet", "Forward to {0}", chosen.read().len())} } }
            }
        }
    }
}
