//! Kenar çubuğu: çalışma alanının kanalları ve altında direkt mesajlar.

use dioxus::prelude::*;
use shared::{Channel, Conversation, Perm, ServerDetail};
use uuid::Uuid;

use super::super::{ServerMenu, use_words};
use crate::{
    Route,
    components::{Avatar, CountBadge, Glyph, Icon},
    pages::{Dialog, GroupModal, channel_glyph},
    store::{Rights, use_store},
};

/// Kategorisi olmayan bölümlerin katlanma kimlikleri.
const DMS: Uuid = Uuid::from_u128(1);

/// `active`: açık olan kanal ya da sohbet.
#[component]
pub fn Sidebar(server: Option<ServerDetail>, active: Option<Uuid>, rights: Rights, dialog: Signal<Option<Dialog>>) -> Element {
    let store = use_store();
    let w = use_words();
    let mut menu = use_signal(|| false);
    let mut new_group = use_signal(|| false);
    let dms_collapsed = store.collapsed.read().contains(&DMS);
    let conversations: Vec<Conversation> =
        store.conversations.read().iter().filter(|c| !dms_collapsed || active == Some(c.id) || store.unread_in(c.id).0 > 0).cloned().collect();

    rsx! {
        aside { class: "channel-sidebar",
            header { class: "sidebar-header",
                if let Some(s) = &server {
                    button { class: "server-menu-button", aria_expanded: menu(), title: "{s.name}", onclick: move |_| menu.toggle(),
                        span { class: "ellipsis", "{s.name}" }
                        Icon { glyph: Glyph::Chevron, size: 16 }
                    }
                    if menu() { ServerMenu { server_id: s.id, rights, dialog, on_close: move |_| menu.set(false) } }
                } else {
                    strong { class: "sidebar-title", "Dediko" }
                }
                Link { class: "icon-button", to: Route::FriendsPage {}, title: "Yeni mesaj", Icon { glyph: Glyph::Pencil, size: 18 } }
            }
            nav { class: "channel-list", aria_label: "Kanallar ve direkt mesajlar",
                if let Some(s) = &server {
                    for c in s.channels_in(None).cloned() {
                        ChannelRow { key: "{c.id}", active: active == Some(c.id), channel: c, rights, dialog }
                    }
                    for cat in s.categories.iter().cloned() {
                        section { key: "{cat.id}", class: "category",
                            div { class: "category-header",
                                SectionToggle { id: cat.id, title: cat.name.clone() }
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
                            for c in s.channels_in(Some(cat.id)).filter(|c| active == Some(c.id) || store.unread_in(c.id).0 > 0 || !store.collapsed.read().contains(&cat.id)).cloned() {
                                ChannelRow { key: "{c.id}", active: active == Some(c.id), channel: c, rights, dialog }
                            }
                        }
                    }
                    if rights.can(Perm::ManageChannels) {
                        button { class: "add-row", onclick: move |_| dialog.set(Some(Dialog::CreateChannel(None))),
                            Icon { glyph: Glyph::Plus, size: 16 } "Kanal ekle" }
                    }
                    if rights.can(Perm::CreateInvite) {
                        button { class: "add-row", title: "Arkadaşlarını davet et", onclick: move |_| dialog.set(Some(Dialog::Invite)),
                            Icon { glyph: Glyph::Invite, size: 16 } "Kişi davet et" }
                    }
                } else if *store.servers_loaded.read() && store.servers.read().is_empty() {
                    p { class: "muted empty-note", "Henüz bir {w.loc} değilsin. Soldaki artı düğmesiyle başla." }
                }
                section { class: "category dm-section",
                    div { class: "category-header",
                        SectionToggle { id: DMS, title: "Direkt mesajlar" }
                    }
                    for c in conversations {
                        DmRow { key: "{c.id}", active: active == Some(c.id), conversation: c }
                    }
                    Link { class: "add-row", to: Route::FriendsPage {}, Icon { glyph: Glyph::Plus, size: 16 } "Yeni mesaj" }
                    button { class: "add-row", onclick: move |_| new_group.set(true), Icon { glyph: Glyph::People, size: 16 } "Yeni grup" }
                }
            }
        }
        if new_group() { GroupModal { on_close: move |_| new_group.set(false) } }
    }
}

/// Bölümü katlayan başlık. Katlıyken sadece açık ya da okunmamış satırlar görünür.
#[component]
fn SectionToggle(id: Uuid, title: String) -> Element {
    let mut collapsed = use_store().collapsed;
    let is_collapsed = collapsed.read().contains(&id);
    rsx! {
        button { class: if is_collapsed { "category-toggle collapsed" } else { "category-toggle" }, aria_expanded: !is_collapsed,
            onclick: move |_| {
                let mut set = collapsed.write();
                if !set.remove(&id) { set.insert(id); }
            },
            Icon { glyph: Glyph::Chevron, size: 14 }
            span { class: "ellipsis", "{title}" }
        }
    }
}

#[component]
fn ChannelRow(channel: Channel, active: bool, rights: Rights, dialog: Signal<Option<Dialog>>) -> Element {
    let (unread, mentions) = use_store().unread_in(channel.id);
    rsx! {
        div { class: super::super::channel_class(active, unread),
            Link { to: Route::ChannelPage { id: channel.server_id, channel: channel.id },
                Icon { glyph: channel_glyph(channel.kind), size: 16 }
                span { class: "channel-name ellipsis", "{channel.name}" }
                if channel.is_private { span { title: "Özel kanal", Icon { glyph: Glyph::Lock, size: 13 } } }
                CountBadge { count: mentions, label: "mesajda anıldın" }
            }
            if rights.can(Perm::ManageChannels) {
                button { class: "icon-button hover-actions", title: "Kanalı düzenle",
                    onclick: move |_| dialog.set(Some(Dialog::EditChannel(channel.clone()))),
                    Icon { glyph: Glyph::Pencil, size: 14 } }
            }
        }
    }
}

#[component]
fn DmRow(conversation: Conversation, active: bool) -> Element {
    let title = conversation.title();
    let peer = conversation.peer();
    let unread = use_store().unread_in(conversation.id).0;
    rsx! {
        Link { class: if active { "dm-item active" } else if unread > 0 { "dm-item unread" } else { "dm-item" }, to: Route::DmPage { id: conversation.id },
            Avatar { name: title.clone(), url: peer.and_then(|p| p.avatar_url.clone()), size: 22, presence: peer.map(|p| p.presence) }
            span { class: "ellipsis", "{title}" }
            CountBadge { count: unread, label: "okunmamış mesaj" }
        }
    }
}
