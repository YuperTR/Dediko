//! Sol panel: sohbet listesi ya da bir topluluğun kanalları, altta sekmeler.

use dioxus::prelude::*;
use shared::{Channel, Conversation, Perm, ServerDetail, ServerSummary};
use uuid::Uuid;

use super::super::{ServerMenu, cap, use_words};
use crate::{
    Route,
    components::{Avatar, CountBadge, Glyph, Icon, Menu, ServerIcon, presence_of, short_date},
    pages::{CreateServerModal, Dialog, GroupModal, JoinServerModal, SavedButton, StatusPicker, channel_glyph},
    session::{use_servers, use_session},
    store::{Rights, use_store},
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NavTab {
    Chats,
    Contacts,
}

/// Panelin çerçevesi ve alt sekmeler.
#[component]
pub fn SidePane(tab: NavTab, children: Element) -> Element {
    let store = use_store();
    let incoming = store.incoming_count();
    let class = |t: NavTab| if t == tab { "active" } else { "" };
    rsx! {
        aside { class: "side-pane",
            div { class: "side-content", {children} }
            nav { class: "bottom-tabs", aria_label: "Bölümler",
                Link { class: class(NavTab::Chats), to: Route::Home {},
                    Icon { glyph: Glyph::Chat, size: 22 } "Sohbetler"
                    CountBadge { count: store.unread_total(), label: "okunmamış mesaj" }
                }
                Link { class: class(NavTab::Contacts), to: Route::FriendsPage {},
                    Icon { glyph: Glyph::People, size: 22 } "Kişiler"
                    if incoming > 0 { span { class: "badge", title: "Bekleyen arkadaşlık isteği", "{incoming}" } }
                }
                Link { to: Route::Settings {}, title: "Ayarlar", Icon { glyph: Glyph::Gear, size: 22 } "Ayarlar" }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Filter {
    All,
    People,
    Communities,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Popup {
    Status,
    New,
    Group,
    Create,
    Join,
}

#[component]
pub fn ChatList(active: Option<Uuid>) -> Element {
    let store = use_store();
    let servers = use_servers();
    let session = use_session();
    let w = use_words();
    let nav = navigator();
    let mut query = use_signal(String::new);
    let mut filter = use_signal(|| Filter::All);
    let mut popup = use_signal(|| None::<Popup>);
    let Some(me) = session.read().me().cloned() else { return rsx! {} };

    let q = shared::search_key(query().trim());
    let matches = |name: &str| q.is_empty() || shared::search_key(name).contains(&q);
    let people: Vec<Conversation> = if filter() == Filter::Communities {
        vec![]
    } else {
        store.conversations.read().iter().filter(|c| matches(&c.title())).cloned().collect()
    };
    let communities: Vec<ServerSummary> = if filter() == Filter::People {
        vec![]
    } else {
        servers.read().iter().filter(|s| matches(&s.name)).cloned().collect()
    };
    let loaded = store.social_loaded() && *store.servers_loaded.read();
    let empty = people.is_empty() && communities.is_empty();
    let close = move |_| popup.set(None);

    rsx! {
        header { class: "side-header",
            div { class: "user-panel",
                button { class: "user-panel-main", title: "Durumunu değiştir", aria_expanded: popup() == Some(Popup::Status),
                    onclick: move |_| popup.set(Some(Popup::Status)),
                    Avatar { name: me.name().to_string(), url: me.avatar_url.clone(), size: 36, presence: presence_of(me.status) }
                }
                if popup() == Some(Popup::Status) {
                    Menu { label: "Durum", on_close: close, StatusPicker { on_done: close } }
                }
            }
            h1 { "Sohbetler" }
            SavedButton { class: "icon-button", compact: true }
            div { class: "new-menu",
                button { class: "icon-button", title: "Yeni", aria_expanded: popup() == Some(Popup::New),
                    onclick: move |_| popup.set(Some(Popup::New)), Icon { glyph: Glyph::Plus, size: 22 }
                }
                if popup() == Some(Popup::New) {
                    Menu { label: "Yeni", on_close: close,
                        button { onclick: move |_| { nav.push(Route::FriendsPage {}); }, Icon { glyph: Glyph::Chat, size: 18 } "Yeni sohbet" }
                        button { onclick: move |_| popup.set(Some(Popup::Group)), Icon { glyph: Glyph::People, size: 18 } "Yeni grup" }
                        button { onclick: move |_| popup.set(Some(Popup::Create)), Icon { glyph: Glyph::People, size: 18 } "{cap(w.base)} oluştur" }
                        button { onclick: move |_| popup.set(Some(Popup::Join)), Icon { glyph: Glyph::Door, size: 18 } "{cap(w.dat)} katıl" }
                    }
                }
            }
        }
        div { class: "side-search",
            input { r#type: "search", value: "{query}", placeholder: "Sohbetlerde ara", aria_label: "Sohbetlerde ara",
                oninput: move |e| query.set(e.value()) }
        }
        div { class: "filter-chips", role: "group", aria_label: "Listeyi süz",
            for (f, label) in [(Filter::All, "Tümü".to_string()), (Filter::People, "Kişiler".into()), (Filter::Communities, cap(w.plural))] {
                button { key: "{label}", class: if filter() == f { "active" }, aria_pressed: filter() == f,
                    onclick: move |_| filter.set(f), "{label}" }
            }
        }
        nav { class: "chat-list", aria_label: "Sohbetler",
            for c in people {
                ConversationRow { key: "{c.id}", active: active == Some(c.id), conversation: c, my_id: me.id }
            }
            if filter() == Filter::All && !communities.is_empty() {
                h3 { class: "list-heading", "{cap(w.plural)}" }
            }
            for s in communities {
                Link { key: "{s.id}", class: "chat-row community-row", to: Route::ServerPage { id: s.id },
                    ServerIcon { name: s.name.clone(), url: s.icon_url.clone(), size: 46 }
                    div { class: "member-text",
                        span { class: "member-name", "{s.name}" }
                        small { class: "muted",
                            if store.unread_in_server(s.id).0 > 0 { "{store.unread_in_server(s.id).0} yeni mesaj" }
                            else if s.owner_id == me.id { "Yöneticisi sensin" } else { "{cap(w.base)}" } }
                    }
                    CountBadge { count: store.unread_in_server(s.id).1, label: "mesajda anıldın", class: "badge mention-badge" }
                    CountBadge { count: store.unread_in_server(s.id).0, label: "okunmamış mesaj" }
                    Icon { glyph: Glyph::Forward, size: 16 }
                }
            }
            if loaded && empty {
                p { class: "muted empty-note",
                    if q.is_empty() { "Burada henüz bir şey yok. Artı düğmesiyle bir sohbet ya da {w.base} başlatabilirsin." }
                    else { "Sonuç bulunamadı." }
                }
            }
        }
        match popup() {
            Some(Popup::Group) => rsx! { GroupModal { on_close: close } },
            Some(Popup::Create) => rsx! { CreateServerModal { on_close: close } },
            Some(Popup::Join) => rsx! { JoinServerModal { on_close: close } },
            _ => rsx! {},
        }
    }
}

#[component]
fn ConversationRow(conversation: Conversation, active: bool, my_id: Uuid) -> Element {
    let unread = use_store().unread_in(conversation.id).0;
    let title = conversation.title();
    let peer = conversation.peer();
    rsx! {
        Link { class: if active { "chat-row dm-item active" } else { "chat-row dm-item" }, to: Route::DmPage { id: conversation.id },
            Avatar { name: title.clone(), url: peer.and_then(|p| p.avatar_url.clone()), size: 46, presence: peer.map(|p| p.presence) }
            div { class: "member-text",
                span { class: "row-top",
                    span { class: "member-name", "{title}" }
                    if let Some(m) = &conversation.last_message { time { class: "muted", {short_date(m.created_at)} } }
                }
                small { class: "muted ellipsis", {conversation.preview(Some(my_id)).unwrap_or_else(|| "Henüz mesaj yok".into())} }
            }
            CountBadge { count: unread, label: "okunmamış mesaj" }
        }
    }
}

/// Bir topluluğun kanalları, sohbet satırları olarak.
#[component]
pub fn ChannelList(server: ServerDetail, active: Option<Uuid>, rights: Rights, dialog: Signal<Option<Dialog>>) -> Element {
    let mut menu = use_signal(|| false);
    rsx! {
        header { class: "side-header",
            Link { class: "icon-button", to: Route::Home {}, title: "Sohbetlere dön", Icon { glyph: Glyph::Back } }
            button { class: "server-menu-button", aria_expanded: menu(), title: "{server.name}", onclick: move |_| menu.toggle(),
                ServerIcon { name: server.name.clone(), url: server.icon_url.clone(), size: 36 }
                span { class: "ellipsis", "{server.name}" }
                Icon { glyph: Glyph::Chevron, size: 16 }
            }
            if rights.can(Perm::CreateInvite) {
                button { class: "icon-button", title: "Arkadaşlarını davet et", onclick: move |_| dialog.set(Some(Dialog::Invite)),
                    Icon { glyph: Glyph::Invite }
                }
            }
            if menu() { ServerMenu { server_id: server.id, rights, dialog, on_close: move |_| menu.set(false) } }
        }
        nav { class: "chat-list", aria_label: "Kanallar",
            for c in server.channels_in(None).cloned() {
                ChannelRow { key: "{c.id}", active: active == Some(c.id), channel: c, rights, dialog }
            }
            for cat in server.categories.iter().cloned() {
                section { key: "{cat.id}", class: "category",
                    div { class: "category-header",
                        h3 { class: "list-heading", "{cat.name}" }
                        if rights.can(Perm::ManageChannels) {
                            span { class: "hover-actions",
                                button { class: "icon-button", title: "Kategoriyi düzenle",
                                    onclick: { let cat = cat.clone(); move |_| dialog.set(Some(Dialog::EditCategory(cat.clone()))) },
                                    Icon { glyph: Glyph::Pencil, size: 14 } }
                                button { class: "icon-button", title: "Kanal oluştur",
                                    onclick: move |_| dialog.set(Some(Dialog::CreateChannel(Some(cat.id)))),
                                    Icon { glyph: Glyph::Plus, size: 14 } }
                            }
                        }
                    }
                    for c in server.channels_in(Some(cat.id)).cloned() {
                        ChannelRow { key: "{c.id}", active: active == Some(c.id), channel: c, rights, dialog }
                    }
                }
            }
        }
    }
}

#[component]
fn ChannelRow(channel: Channel, active: bool, rights: Rights, dialog: Signal<Option<Dialog>>) -> Element {
    let store = use_store();
    let (unread, mentions) = store.unread_in(channel.id);
    // Son mesaj sadece kanal bu oturumda açıldıysa bilinir; yoksa konu ya da tür gösterilir.
    let last = store.messages.read().get(&channel.id).and_then(|e| e.items.last().cloned());
    let detail = match &last {
        Some(m) => format!("{}: {}", m.author.name(), m.summary()),
        None => channel.topic.clone().unwrap_or_else(|| channel.kind.label().into()),
    };
    rsx! {
        div { class: if active { "channel-item active" } else { "channel-item" },
            Link { class: "chat-row", to: Route::ChannelPage { id: channel.server_id, channel: channel.id },
                div { class: "channel-avatar", Icon { glyph: channel_glyph(channel.kind) } }
                div { class: "member-text",
                    span { class: "row-top",
                        span { class: "member-name channel-name", "{channel.name}" }
                        if channel.is_private { span { class: "muted", title: "Özel kanal", Icon { glyph: Glyph::Lock, size: 13 } } }
                        if let Some(m) = &last { time { class: "muted", {short_date(m.created_at)} } }
                    }
                    small { class: "muted ellipsis", "{detail}" }
                }
                CountBadge { count: mentions, label: "mesajda anıldın", class: "badge mention-badge" }
                CountBadge { count: unread, label: "okunmamış mesaj" }
            }
            if rights.can(Perm::ManageChannels) {
                button { class: "icon-button hover-actions", title: "Kanalı düzenle",
                    onclick: move |_| dialog.set(Some(Dialog::EditChannel(channel.clone()))),
                    Icon { glyph: Glyph::Pencil, size: 14 } }
            }
        }
    }
}
