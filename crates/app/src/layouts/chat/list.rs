//! Sol panel: sohbet listesi ya da bir topluluğun kanalları, altta sekmeler.

use shared::t;
use shared::ts;
use dioxus::prelude::*;
use shared::{Channel, Conversation, Perm, ServerDetail, ServerSummary};
use uuid::Uuid;

use super::super::{ServerMenu, cap, use_words};
use crate::{
    Route,
    components::{Avatar, CountBadge, Glyph, Icon, Menu, ServerIcon, presence_of, short_date},
    pages::{MutedIcon, CreateServerModal, Dialog, GroupModal, JoinServerModal, SavedButton, ThreadsButton, StatusPicker, channel_glyph},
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
            nav { class: "bottom-tabs", aria_label: ts!("Bölümler", "Sections"),
                Link { class: class(NavTab::Chats), to: Route::Home {},
                    Icon { glyph: Glyph::Chat, size: 22 } {ts!("Sohbetler", "Chats")}
                    CountBadge { count: store.unread_total(), label: ts!("okunmamış mesaj", "unread messages") }
                }
                Link { class: class(NavTab::Contacts), to: Route::FriendsPage {},
                    Icon { glyph: Glyph::People, size: 22 } {ts!("Kişiler", "People")}
                    if incoming > 0 { span { class: "badge", title: ts!("Bekleyen arkadaşlık isteği", "Pending friend requests"), "{incoming}" } }
                }
                Link { to: Route::Settings {}, title: ts!("Ayarlar", "Settings"), Icon { glyph: Glyph::Gear, size: 22 } {ts!("Ayarlar", "Settings")} }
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
                button { class: "user-panel-main", title: ts!("Durumunu değiştir", "Change your status"), aria_expanded: popup() == Some(Popup::Status),
                    onclick: move |_| popup.set(Some(Popup::Status)),
                    Avatar { name: me.name().to_string(), url: me.avatar_url.clone(), size: 36, presence: presence_of(me.status) }
                }
                if popup() == Some(Popup::Status) {
                    Menu { label: ts!("Durum", "Status"), on_close: close, StatusPicker { on_done: close } }
                }
            }
            h1 { {ts!("Sohbetler", "Chats")} }
            ThreadsButton { class: "icon-button", compact: true }
            SavedButton { class: "icon-button", compact: true }
            div { class: "new-menu",
                button { class: "icon-button", title: ts!("Yeni", "New"), aria_expanded: popup() == Some(Popup::New),
                    onclick: move |_| popup.set(Some(Popup::New)), Icon { glyph: Glyph::Plus, size: 22 }
                }
                if popup() == Some(Popup::New) {
                    Menu { label: ts!("Yeni", "New"), on_close: close,
                        button { onclick: move |_| { nav.push(Route::FriendsPage {}); }, Icon { glyph: Glyph::Chat, size: 18 } {ts!("Yeni sohbet", "New chat")} }
                        button { onclick: move |_| popup.set(Some(Popup::Group)), Icon { glyph: Glyph::People, size: 18 } {ts!("Yeni grup", "New group")} }
                        button { onclick: move |_| popup.set(Some(Popup::Create)), Icon { glyph: Glyph::People, size: 18 } {cap(&t!("{0} oluştur", "create a {0}", w.base))} }
                        button { onclick: move |_| popup.set(Some(Popup::Join)), Icon { glyph: Glyph::Door, size: 18 } {cap(&t!("{0} katıl", "join a {0}", w.dat))} }
                    }
                }
            }
        }
        div { class: "side-search",
            input { r#type: "search", value: "{query}", placeholder: ts!("Sohbetlerde ara", "Search chats"), aria_label: ts!("Sohbetlerde ara", "Search chats"),
                oninput: move |e| query.set(e.value()) }
        }
        div { class: "filter-chips", role: "group", aria_label: ts!("Listeyi süz", "Filter the list"),
            for (f, label) in [(Filter::All, ts!("Tümü", "All").to_string()), (Filter::People, ts!("Kişiler", "People").into()), (Filter::Communities, cap(w.plural))] {
                button { key: "{label}", class: if filter() == f { "active" }, aria_pressed: filter() == f,
                    onclick: move |_| filter.set(f), "{label}" }
            }
        }
        nav { class: "chat-list", aria_label: ts!("Sohbetler", "Chats"),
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
                            if store.unread_in_server(s.id).0 > 0 { {t!("{0} yeni mesaj", "{0} new messages", store.unread_in_server(s.id).0)} }
                            else if s.owner_id == me.id { {ts!("Yöneticisi sensin", "You run it")} } else { "{cap(w.base)}" } }
                    }
                    CountBadge { count: store.unread_in_server(s.id).1, label: ts!("mesajda anıldın", "mentions"), class: "badge mention-badge" }
                    CountBadge { count: store.unread_in_server(s.id).0, label: ts!("okunmamış mesaj", "unread messages") }
                    Icon { glyph: Glyph::Forward, size: 16 }
                }
            }
            if loaded && empty {
                p { class: "muted empty-note",
                    if q.is_empty() { {t!("Burada henüz bir şey yok. Artı düğmesiyle bir sohbet ya da {0} başlatabilirsin.", "Nothing here yet. Start a chat or a {0} with the plus button.", w.base)} }
                    else { {ts!("Sonuç bulunamadı.", "No results.")} }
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
                small { class: "muted ellipsis", {conversation.preview(Some(my_id)).unwrap_or_else(|| ts!("Henüz mesaj yok", "No messages yet").into())} }
            }
            MutedIcon { target: conversation.id }
            CountBadge { count: unread, label: ts!("okunmamış mesaj", "unread messages") }
        }
    }
}

/// Bir topluluğun kanalları, sohbet satırları olarak.
#[component]
pub fn ChannelList(server: ServerDetail, active: Option<Uuid>, rights: Rights, dialog: Signal<Option<Dialog>>) -> Element {
    let mut menu = use_signal(|| false);
    rsx! {
        header { class: "side-header",
            Link { class: "icon-button", to: Route::Home {}, title: ts!("Sohbetlere dön", "Back to chats"), Icon { glyph: Glyph::Back } }
            button { class: "server-menu-button", aria_expanded: menu(), title: "{server.name}", onclick: move |_| menu.toggle(),
                ServerIcon { name: server.name.clone(), url: server.icon_url.clone(), size: 36 }
                span { class: "ellipsis", "{server.name}" }
                Icon { glyph: Glyph::Chevron, size: 16 }
            }
            if rights.can(Perm::CreateInvite) {
                button { class: "icon-button", title: ts!("Arkadaşlarını davet et", "Invite your friends"), onclick: move |_| dialog.set(Some(Dialog::Invite)),
                    Icon { glyph: Glyph::Invite }
                }
            }
            if menu() { ServerMenu { server_id: server.id, rights, dialog, on_close: move |_| menu.set(false) } }
        }
        nav { class: "chat-list", aria_label: ts!("Kanallar", "Channels"),
            for c in server.channels_in(None).cloned() {
                ChannelRow { key: "{c.id}", active: active == Some(c.id), channel: c, rights, dialog }
            }
            for cat in server.categories.iter().cloned() {
                section { key: "{cat.id}", class: "category",
                    div { class: "category-header",
                        h3 { class: "list-heading", "{cat.name}" }
                        if rights.can(Perm::ManageChannels) {
                            span { class: "hover-actions",
                                button { class: "icon-button", title: ts!("Kategoriyi düzenle", "Edit category"),
                                    onclick: { let cat = cat.clone(); move |_| dialog.set(Some(Dialog::EditCategory(cat.clone()))) },
                                    Icon { glyph: Glyph::Pencil, size: 14 } }
                                button { class: "icon-button", title: ts!("Kanal oluştur", "Create channel"),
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
    let (room_id, server_id, voice) = (channel.id, channel.server_id, channel.kind == shared::ChannelKind::Voice);
    rsx! {
        div { class: if active { "channel-item active" } else { "channel-item" },
            Link { class: "chat-row", to: Route::ChannelPage { id: channel.server_id, channel: channel.id },
                div { class: "channel-avatar", Icon { glyph: channel_glyph(channel.kind) } }
                div { class: "member-text",
                    span { class: "row-top",
                        span { class: "member-name channel-name", "{channel.name}" }
                        if channel.is_private { span { class: "muted", title: ts!("Özel kanal", "Private channel"), Icon { glyph: Glyph::Lock, size: 13 } } }
                        if let Some(m) = &last { time { class: "muted", {short_date(m.created_at)} } }
                    }
                    small { class: "muted ellipsis", "{detail}" }
                }
                MutedIcon { target: channel.id }
                CountBadge { count: mentions, label: ts!("mesajda anıldın", "mentions"), class: "badge mention-badge" }
                CountBadge { count: unread, label: ts!("okunmamış mesaj", "unread messages") }
            }
            if rights.can(Perm::ManageChannels) {
                button { class: "icon-button hover-actions", title: ts!("Kanalı düzenle", "Edit channel"),
                    onclick: move |_| dialog.set(Some(Dialog::EditChannel(channel.clone()))),
                    Icon { glyph: Glyph::Pencil, size: 14 } }
            }
        }
        if voice { crate::pages::rooms::VoiceMembers { room: room_id, server_id: Some(server_id) } }
    }
}
