//! Sol kenar çubuğu: sunucudayken kanallar, dışarıdayken DM'ler; altta kullanıcı paneli.

use dioxus::prelude::*;
use shared::{Category, Channel, Conversation, ServerDetail};
use uuid::Uuid;

use crate::{
    Route,
    components::{Avatar, Glyph, Icon, Menu, presence_of},
    pages::{Dialog, StatusPicker, channel_glyph},
    session::use_session,
    store::use_store,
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
    let nav_class = |on: bool| if on { "home-link active" } else { "home-link" };

    rsx! {
        div { class: "server-pane",
            aside { class: "channel-sidebar",
                nav { class: "home-links",
                    Link { class: nav_class(matches!(route, Route::Home {})), to: Route::Home {},
                        Icon { glyph: Glyph::Home } span { "Ana sayfa" }
                    }
                    Link { class: nav_class(matches!(route, Route::FriendsPage {})), to: Route::FriendsPage {},
                        Icon { glyph: Glyph::People } span { "Arkadaşlar" }
                        if incoming > 0 { span { class: "badge", title: "Bekleyen istek", "{incoming}" } }
                    }
                }
                div { class: "category-header dm-heading",
                    span { "Direkt mesajlar" }
                    Link { class: "icon-button", to: Route::FriendsPage {}, title: "Yeni sohbet", Icon { glyph: Glyph::Plus, size: 16 } }
                }
                nav { class: "channel-list dm-list", aria_label: "Direkt mesajlar",
                    for c in store.conversations.read().iter().cloned() {
                        ConversationItem { key: "{c.id}", active: active == Some(c.id), conversation: c, my_id }
                    }
                    if store.social_loaded() && store.conversations.read().is_empty() {
                        p { class: "muted empty-note", "Henüz sohbetin yok. Arkadaşlar sayfasından birine yazabilirsin." }
                    }
                }
                UserPanel {}
            }
            section { class: "channel-view", Outlet::<Route> {} }
        }
    }
}

#[component]
fn ConversationItem(conversation: Conversation, active: bool, my_id: Option<Uuid>) -> Element {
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
        }
    }
}

#[component]
pub fn ChannelSidebar(server: ServerDetail, active: Option<Uuid>, is_owner: bool, dialog: Signal<Option<Dialog>>) -> Element {
    let mut menu = use_signal(|| false);
    let nav = navigator();
    let id = server.id;
    let mut open = move |d: Dialog| {
        menu.set(false);
        dialog.set(Some(d));
    };

    rsx! {
        aside { class: "channel-sidebar",
            header { class: "sidebar-header",
                button { class: "server-menu-button", aria_expanded: menu(), title: "{server.name}",
                    onclick: move |_| menu.toggle(),
                    span { class: "ellipsis", "{server.name}" }
                    Icon { glyph: Glyph::Chevron, size: 16 }
                }
                button { class: "icon-button", title: "Arkadaşlarını davet et", onclick: move |_| open(Dialog::Invite),
                    Icon { glyph: Glyph::Invite }
                }
                if menu() {
                    Menu { label: "Sunucu menüsü", on_close: move |_| menu.set(false),
                        button { onclick: move |_| open(Dialog::Invite), Icon { glyph: Glyph::Invite, size: 18 } "Davet et" }
                        if is_owner {
                            button { onclick: move |_| open(Dialog::CreateChannel(None)), Icon { glyph: Glyph::Plus, size: 18 } "Kanal oluştur" }
                            button { onclick: move |_| open(Dialog::CreateCategory), Icon { glyph: Glyph::Folder, size: 18 } "Kategori oluştur" }
                        }
                        button { onclick: move |_| { nav.push(Route::ServerSettingsPage { id }); },
                            Icon { glyph: if is_owner { Glyph::Gear } else { Glyph::Door }, size: 18 }
                            if is_owner { "Sunucu ayarları" } else { "Sunucudan ayrıl" }
                        }
                    }
                }
            }
            nav { class: "channel-list", aria_label: "Kanallar",
                for c in server.channels_in(None).cloned() {
                    ChannelItem { key: "{c.id}", channel: c, active, is_owner, dialog }
                }
                for cat in server.categories.iter().cloned() {
                    CategoryGroup { key: "{cat.id}", channels: server.channels_in(Some(cat.id)).cloned().collect::<Vec<_>>(),
                        category: cat, active, is_owner, dialog }
                }
            }
            UserPanel {}
        }
    }
}

/// Başlığına tıklayınca katlanan kategori. Katlıyken sadece açık olan kanal görünür.
#[component]
fn CategoryGroup(
    category: Category,
    channels: Vec<Channel>,
    active: Option<Uuid>,
    is_owner: bool,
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
                if is_owner {
                    span { class: "hover-actions",
                        button { class: "icon-button", title: "Kategoriyi düzenle",
                            onclick: move |_| dialog.set(Some(Dialog::EditCategory(category.clone()))),
                            Icon { glyph: Glyph::Pencil, size: 14 } }
                        button { class: "icon-button", title: "Kanal oluştur",
                            onclick: move |_| dialog.set(Some(Dialog::CreateChannel(Some(id)))),
                            Icon { glyph: Glyph::Plus, size: 14 } }
                    }
                }
            }
            for c in channels.into_iter().filter(|c| !is_collapsed || active == Some(c.id)) {
                ChannelItem { key: "{c.id}", channel: c, active, is_owner, dialog }
            }
        }
    }
}

#[component]
fn ChannelItem(channel: Channel, active: Option<Uuid>, is_owner: bool, dialog: Signal<Option<Dialog>>) -> Element {
    let class = if active == Some(channel.id) { "channel-item active" } else { "channel-item" };
    rsx! {
        div { class,
            Link { to: Route::ChannelPage { id: channel.server_id, channel: channel.id },
                Icon { glyph: channel_glyph(channel.kind), size: 18 }
                span { class: "channel-name", "{channel.name}" }
                if channel.is_private { span { title: "Özel kanal", Icon { glyph: Glyph::Lock, size: 13 } } }
            }
            if is_owner {
                button { class: "icon-button hover-actions", title: "Kanalı düzenle",
                    onclick: move |_| dialog.set(Some(Dialog::EditChannel(channel.clone()))),
                    Icon { glyph: Glyph::Pencil, size: 14 } }
            }
        }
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
                Menu { label: "Durum", on_close: move |_| open.set(false),
                    StatusPicker { on_done: move |_| open.set(false) }
                }
            }
            button { class: "user-panel-main", title: "Durumunu değiştir", aria_expanded: open(),
                onclick: move |_| open.toggle(),
                Avatar { name: me.name().to_string(), url: me.avatar_url.clone(), size: 34, presence: presence_of(me.status) }
                div { class: "member-text",
                    span { class: "member-name", "{me.name()}" }
                    small { class: "muted ellipsis", "{status}" }
                }
            }
            Link { class: "icon-button", to: Route::Settings {}, title: "Ayarlar", Icon { glyph: Glyph::Gear } }
        }
    }
}
