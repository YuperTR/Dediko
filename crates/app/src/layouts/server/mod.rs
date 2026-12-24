//! Sunucu düzeni (Discord tarzı): solda sunucu şeridi, yanında kanal ya da
//! sohbet listesi, ortada mesajlar, sağda üyeler. Stiller: `assets/server.css`.

mod sidebar;

use shared::ts;
use dioxus::prelude::*;
use shared::{Channel, Member, ServerDetail};

use super::{MemberGroups, SettingsTab};
use crate::{
    Route,
    components::{CountBadge, Glyph, Icon, ServerIcon},
    pages::{ChannelChat, CreateServerModal, Dialog, HeaderTools, JoinServerModal, channel_glyph},
    session::use_servers,
    store::{Connection, Rights, use_store},
};

pub use sidebar::HomeLayout;
use sidebar::ChannelSidebar;

/// Sunucu şeridi ve seçili sayfa.
#[component]
pub fn Shell() -> Element {
    let store = use_store();
    let servers = use_servers();
    let route = use_route::<Route>();
    let mut show_create = use_signal(|| false);
    let mut show_join = use_signal(|| false);
    let active_server = match route {
        Route::ServerPage { id } | Route::ChannelPage { id, .. } => Some(id),
        _ => None,
    };
    let rail_class = |on: bool, unread: bool| match (on, unread) {
        (true, _) => "rail-item active",
        (false, true) => "rail-item unread",
        (false, false) => "rail-item",
    };
    let dms = store.unread_dms();
    let incoming = store.incoming_count();

    rsx! {
        div { class: "shell",
            nav { class: "server-rail", aria_label: ts!("Sunucular", "Servers"),
                Link { class: rail_class(active_server.is_none(), dms > 0), to: Route::Home {}, title: ts!("Ana sayfa", "Home"),
                    div { class: "rail-home", Icon { glyph: Glyph::Home, size: 24 } }
                    CountBadge { count: incoming as i64 + dms, label: ts!("okunmamış mesaj ya da istek", "unread messages or requests"), class: "badge rail-badge" }
                }
                div { class: "rail-separator" }
                for s in servers.read().iter().cloned() {
                    Link { key: "{s.id}", class: rail_class(active_server == Some(s.id), store.unread_in_server(s.id).0 > 0), to: Route::ServerPage { id: s.id },
                        ServerIcon { name: s.name.clone(), url: s.icon_url.clone() }
                        CountBadge { count: store.unread_in_server(s.id).1, label: ts!("mesajda anıldın", "mentions"), class: "badge rail-badge" }
                    }
                }
                button { class: "rail-action", title: ts!("Sunucu oluştur", "Create a server"), onclick: move |_| show_create.set(true),
                    Icon { glyph: Glyph::Plus, size: 22 }
                }
                button { class: "rail-action", title: ts!("Sunucuya katıl", "Join a server"), onclick: move |_| show_join.set(true),
                    Icon { glyph: Glyph::Door, size: 22 }
                }
                Link { class: "rail-action", to: Route::DiscoverPage {}, title: ts!("Herkese açık sunucuları keşfet", "Explore public servers"),
                    Icon { glyph: Glyph::Compass, size: 22 }
                }
            }
            div { class: "shell-content",
                if *store.connection.read() == Connection::Reconnecting {
                    div { class: "connection-banner", role: "status", {ts!("Bağlantı koptu, yeniden bağlanılıyor...", "Connection lost, reconnecting...")} }
                }
                Outlet::<Route> {}
            }
        }
        if show_create() { CreateServerModal { on_close: move |_| show_create.set(false) } }
        if show_join() { JoinServerModal { on_close: move |_| show_join.set(false) } }
    }
}

#[component]
pub fn ServerView(
    server: ServerDetail,
    members: Vec<Member>,
    active: Option<Channel>,
    rights: Rights,
    dialog: Signal<Option<Dialog>>,
) -> Element {
    let store = use_store();
    let mut show_members = store.show_members;
    let server_id = server.id;
    rsx! {
        div { class: "server-pane",
            ChannelSidebar { server, active: super::channel_id(&active), rights, dialog }
            section { class: "channel-view",
                match active {
                    // key: kanal değişince yazma kutusu dahil her şey sıfırlansın.
                    Some(c) => rsx! {
                        div { key: "{c.id}", class: "channel-content",
                            header { class: "channel-header",
                                // Sadece tek panel gösteren dar ekranlarda görünür.
                                Link { class: "icon-button back-link", to: Route::ServerPage { id: server_id }, title: ts!("Kanallara dön", "Back to channels"), Icon { glyph: Glyph::Back } }
                                Icon { glyph: channel_glyph(c.kind) }
                                h2 { "{c.name}" }
                                if let Some(topic) = &c.topic { span { class: "muted topic", title: "{topic}", "{topic}" } }
                                HeaderTools {}
                                button { class: if show_members() { "icon-button members-toggle active" } else { "icon-button members-toggle" },
                                    title: if show_members() { {ts!("Üye listesini gizle", "Hide member list")} } else { {ts!("Üye listesini göster", "Show member list")} },
                                    aria_pressed: show_members(),
                                    onclick: move |_| show_members.toggle(),
                                    Icon { glyph: Glyph::People }
                                }
                            }
                            ChannelChat { channel: c.clone() }
                        }
                    },
                    None => rsx! { div { class: "pane-message muted", {ts!("Bir kanal seç.", "Pick a channel.")} } },
                }
            }
            if show_members() {
                aside { class: "member-list", aria_label: ts!("Üyeler", "Members"), MemberGroups { server_id, members } }
            }
        }
    }
}

/// Tam ekran ayarlar. Esc ya da kapatma düğmesi geldiğin yere döndürür.
#[component]
pub fn SettingsFrame(
    title: String,
    tabs: Vec<SettingsTab>,
    active: usize,
    on_select: EventHandler<usize>,
    on_close: EventHandler<()>,
    children: Element,
) -> Element {
    rsx! {
        div { class: "settings-frame", tabindex: "-1",
            // Esc'in çalışması için odak bu ekranda olmalı.
            onmounted: move |e| async move { let _ = e.set_focus(true).await; },
            onkeydown: move |e| if e.key() == Key::Escape { on_close.call(()) },
            nav { class: "settings-nav", aria_label: "{title}",
                h2 { class: "muted", "{title}" }
                for (i, t) in tabs.iter().enumerate() {
                    button { key: "{t.label}", class: if i == active { "active" },
                        onclick: move |_| on_select.call(i), "{t.label}" }
                }
            }
            main { class: "settings-main",
                div { class: "settings-content",
                    h1 { {tabs.get(active).map(|t| t.label.clone())} }
                    {children}
                }
                button { class: "settings-close", title: ts!("Kapat (Esc)", "Close (Esc)"), onclick: move |_| on_close.call(()),
                    Icon { glyph: Glyph::Close }
                    small { "Esc" }
                }
            }
        }
    }
}
