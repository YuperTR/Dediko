//! Sol kenar çubuğu: sunucudayken kanallar, dışarıdayken DM'ler; altta kullanıcı paneli.

use shared::ts;
use dioxus::prelude::*;
use shared::{Category, Channel, ChannelKind, Conversation, Perm, ServerDetail};
use uuid::Uuid;

use super::super::ServerMenu;
use crate::{
    Route,
    components::{Avatar, CountBadge, Glyph, Icon, Menu, presence_of},
    pages::{MutedIcon, Dialog, GroupModal, SavedButton, ThreadsButton, StatusPicker, channel_glyph},
    session::use_session,
    store::{Rights, use_store},
};

/// Ana sayfa, arkadaşlar ve DM'ler: solda sohbet listesi.
#[component]
pub fn HomeLayout() -> Element {
    let store = use_store();
    let session = use_session();
    let route = use_route::<Route>();
    let active = match route {
        Route::DmPage { id } => Some(id),
        _ => None,
    };
    let my_id = session.read().me().map(|m| m.id);
    let incoming = store.incoming_count();
    let mut new_group = use_signal(|| false);
    let nav_class = |on: bool| if on { "home-link active" } else { "home-link" };

    rsx! {
        div { class: "server-pane",
            aside { class: "channel-sidebar",
                nav { class: "home-links",
                    Link { class: nav_class(matches!(route, Route::Home {})), to: Route::Home {},
                        Icon { glyph: Glyph::Home } span { {ts!("Ana sayfa", "Home")} }
                    }
                    Link { class: nav_class(matches!(route, Route::FriendsPage {})), to: Route::FriendsPage {},
                        Icon { glyph: Glyph::People } span { {ts!("Arkadaşlar", "Friends")} }
                        if incoming > 0 { span { class: "badge", title: ts!("Bekleyen istek", "Pending requests"), "{incoming}" } }
                    }
                    ThreadsButton { class: "home-link" }
                    SavedButton { class: "home-link" }
                }
                div { class: "category-header dm-heading",
                    span { {ts!("Direkt mesajlar", "Direct messages")} }
                    Link { class: "icon-button", to: Route::FriendsPage {}, title: ts!("Yeni sohbet", "New chat"), Icon { glyph: Glyph::Plus, size: 16 } }
                    button { class: "icon-button", title: ts!("Yeni grup", "New group"), onclick: move |_| new_group.set(true), Icon { glyph: Glyph::People, size: 16 } }
                }
                nav { class: "channel-list dm-list", aria_label: ts!("Direkt mesajlar", "Direct messages"),
                    for c in store.conversations.read().iter().cloned() {
                        ConversationItem { key: "{c.id}", active: active == Some(c.id), conversation: c, my_id }
                    }
                    if store.social_loaded() && store.conversations.read().is_empty() {
                        p { class: "muted empty-note", {ts!("Henüz sohbetin yok. Arkadaşlar sayfasından birine yazabilirsin.", "No chats yet. You can message someone from the Friends page.")} }
                    }
                }
                UserPanel {}
            }
            section { class: "channel-view", Outlet::<Route> {} }
        }
        if new_group() { GroupModal { on_close: move |_| new_group.set(false) } }
    }
}

#[component]
fn ConversationItem(conversation: Conversation, active: bool, my_id: Option<Uuid>) -> Element {
    let unread = use_store().unread_in(conversation.id).0;
    let title = conversation.title();
    let peer = conversation.peer().cloned();
    let preview = conversation.preview(my_id);
    rsx! {
        Link { class: if active { "dm-item active" } else { "dm-item" }, to: Route::DmPage { id: conversation.id },
            Avatar { name: title.clone(), url: peer.as_ref().and_then(|p| p.avatar_url.clone()), size: 34,
                presence: peer.as_ref().map(|p| p.presence) }
            div { class: "member-text",
                span { class: "member-name", "{title}" }
                if let Some(p) = preview { small { class: "muted ellipsis", "{p}" } }
            }
            MutedIcon { target: conversation.id }
            CountBadge { count: unread, label: ts!("okunmamış mesaj", "unread messages") }
        }
    }
}

#[component]
pub fn ChannelSidebar(server: ServerDetail, active: Option<Uuid>, rights: Rights, dialog: Signal<Option<Dialog>>) -> Element {
    let mut menu = use_signal(|| false);

    rsx! {
        aside { class: "channel-sidebar",
            header { class: "sidebar-header",
                button { class: "server-menu-button", aria_expanded: menu(), title: "{server.name}",
                    onclick: move |_| menu.toggle(),
                    span { class: "ellipsis", "{server.name}" }
                    Icon { glyph: Glyph::Chevron, size: 16 }
                }
                if rights.can(Perm::CreateInvite) {
                    button { class: "icon-button", title: ts!("Arkadaşlarını davet et", "Invite your friends"), onclick: move |_| dialog.set(Some(Dialog::Invite)),
                        Icon { glyph: Glyph::Invite }
                    }
                }
                if menu() {
                    ServerMenu { server_id: server.id, rights, dialog, on_close: move |_| menu.set(false) }
                }
            }
            nav { class: "channel-list", aria_label: ts!("Kanallar", "Channels"),
                for c in server.channels_in(None).cloned() {
                    ChannelItem { key: "{c.id}", channel: c, active, rights, dialog }
                }
                for cat in server.categories.iter().cloned() {
                    CategoryGroup { key: "{cat.id}", channels: server.channels_in(Some(cat.id)).cloned().collect::<Vec<_>>(),
                        category: cat, active, rights, dialog }
                }
            }
            UserPanel {}
        }
    }
}

/// Başlığına tıklayınca katlanan kategori. Katlıyken sadece açık ya da okunmamış kanallar görünür.
#[component]
fn CategoryGroup(
    category: Category,
    channels: Vec<Channel>,
    active: Option<Uuid>,
    rights: Rights,
    dialog: Signal<Option<Dialog>>,
) -> Element {
    let store = use_store();
    let mut collapsed = store.collapsed;
    let id = category.id;
    let is_collapsed = collapsed.read().contains(&id);

    rsx! {
        div { class: if is_collapsed { "category collapsed" } else { "category" },
            div { class: "category-header",
                button { class: "category-toggle", aria_expanded: !is_collapsed,
                    onclick: move |_| {
                        let mut set = collapsed.write();
                        if !set.remove(&id) { set.insert(id); }
                    },
                    Icon { glyph: Glyph::Chevron, size: 12 }
                    span { "{category.name}" }
                }
                if rights.can(Perm::ManageChannels) {
                    span { class: "hover-actions",
                        button { class: "icon-button", title: ts!("Kategoriyi düzenle", "Edit category"),
                            onclick: move |_| dialog.set(Some(Dialog::EditCategory(category.clone()))),
                            Icon { glyph: Glyph::Pencil, size: 14 } }
                        button { class: "icon-button", title: ts!("Kanal oluştur", "Create channel"),
                            onclick: move |_| dialog.set(Some(Dialog::CreateChannel(Some(id)))),
                            Icon { glyph: Glyph::Plus, size: 14 } }
                    }
                }
            }
            for c in channels.into_iter().filter(|c| !is_collapsed || active == Some(c.id) || store.unread_in(c.id).0 > 0) {
                ChannelItem { key: "{c.id}", channel: c, active, rights, dialog }
            }
        }
    }
}

#[component]
fn ChannelItem(channel: Channel, active: Option<Uuid>, rights: Rights, dialog: Signal<Option<Dialog>>) -> Element {
    let (unread, mentions) = use_store().unread_in(channel.id);
    let class = super::super::channel_class(active == Some(channel.id), unread);
    let (room_id, server_id, voice) = (channel.id, channel.server_id, channel.kind == ChannelKind::Voice);
    rsx! {
        div { class,
            Link { to: Route::ChannelPage { id: channel.server_id, channel: channel.id },
                Icon { glyph: channel_glyph(channel.kind), size: 18 }
                span { class: "channel-name", "{channel.name}" }
                if channel.is_private { span { title: ts!("Özel kanal", "Private channel"), Icon { glyph: Glyph::Lock, size: 13 } } }
                MutedIcon { target: channel.id }
                CountBadge { count: mentions, label: ts!("mesajda anıldın", "mentions") }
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

/// Kendi adım ve durumum; tıklayınca durum menüsü açılır.
#[component]
fn UserPanel() -> Element {
    let session = use_session();
    let mut open = use_signal(|| false);
    let Some(me) = session.read().me().cloned() else { return rsx! {} };
    let status = me.custom_status.clone().unwrap_or_else(|| me.status.label().into());

    rsx! {
        div { class: "user-panel",
            if open() {
                Menu { label: ts!("Durum", "Status"), on_close: move |_| open.set(false),
                    StatusPicker { on_done: move |_| open.set(false) }
                }
            }
            button { class: "user-panel-main", title: ts!("Durumunu değiştir", "Change your status"), aria_expanded: open(),
                onclick: move |_| open.toggle(),
                Avatar { name: me.name().to_string(), url: me.avatar_url.clone(), size: 34, presence: presence_of(me.status) }
                div { class: "member-text",
                    span { class: "member-name", "{me.name()}" }
                    small { class: "muted ellipsis", "{status}" }
                }
            }
            Link { class: "icon-button", to: Route::Settings {}, title: ts!("Ayarlar", "Settings"), Icon { glyph: Glyph::Gear } }
        }
    }
}
