//! Çalışma alanı düzeni (Slack tarzı): solda dar şerit ve kanallarla DM'lerin
//! birlikte durduğu kenar çubuğu, ortada düz mesaj akışı, sağda ayrıntılar.
//! DM'de ya da ana sayfadayken de son açılan çalışma alanının kanalları görünür.
//! Stiller: `assets/workspace.css`.

mod sidebar;

use shared::t;
use shared::ts;
use dioxus::prelude::*;
use shared::{Channel, Member, Perm, ServerDetail};

use super::{MemberGroups, SettingsTab, cap, use_words};
use crate::{
    Route,
    components::{Avatar, CountBadge, Glyph, Icon, Menu, ServerIcon, presence_of},
    pages::{ChannelChat, CreateServerModal, Dialog, HeaderTools, JoinServerModal, SavedButton, ThreadsButton, ServerDialogs, StatusPicker, channel_glyph},
    session::{use_servers, use_session},
    store::{Connection, Rights, use_store},
};

use sidebar::Sidebar;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Popup {
    Switch,
    Status,
    Create,
    Join,
}

/// Dar şerit ve seçili sayfa.
#[component]
pub fn Shell() -> Element {
    let store = use_store();
    let servers = use_servers();
    let session = use_session();
    let route = use_route::<Route>();
    let w = use_words();
    let nav = navigator();
    let mut popup = use_signal(|| None::<Popup>);
    let close = move |_| popup.set(None);
    let Some(me) = session.read().me().cloned() else { return rsx! {} };
    let current_id = store.current_server();
    let current = servers.read().iter().find(|s| Some(s.id) == current_id).cloned();
    let incoming = store.incoming_count();
    // Açık olmayan çalışma alanlarında yeni mesaj var mı?
    let elsewhere = servers.read().iter().any(|s| Some(s.id) != current_id && store.unread_in_server(s.id).0 > 0);
    let rail_class = |on: bool| if on { "rail-link active" } else { "rail-link" };

    rsx! {
        div { class: "shell",
            nav { class: "rail", aria_label: ts!("Gezinme", "Navigation"),
                div { class: "switcher",
                    button { class: "switcher-button", title: cap(&t!("{0} değiştir", "switch {0}", w.base)), aria_expanded: popup() == Some(Popup::Switch),
                        onclick: move |_| popup.set(Some(Popup::Switch)),
                        match current {
                            Some(s) => rsx! { ServerIcon { name: s.name, url: s.icon_url, size: 40 } },
                            None => rsx! { div { class: "server-icon", style: "width: 40px; height: 40px;", Icon { glyph: Glyph::Plus } } },
                        }
                        if elsewhere { span { class: "unread-dot", title: t!("Başka bir {0} yeni mesaj var", "New messages in another {0}", w.loc) } }
                    }
                    if popup() == Some(Popup::Switch) {
                        Menu { label: "{cap(w.plural)}", on_close: close,
                            for s in servers.read().iter().cloned() {
                                button { key: "{s.id}", class: "switcher-item",
                                    onclick: move |_| { popup.set(None); nav.push(Route::ServerPage { id: s.id }); },
                                    ServerIcon { name: s.name.clone(), url: s.icon_url.clone(), size: 32 }
                                    span { class: "ellipsis", "{s.name}" }
                                    CountBadge { count: store.unread_in_server(s.id).0, label: ts!("okunmamış mesaj", "unread messages") }
                                    if Some(s.id) == current_id { Icon { glyph: Glyph::Check, size: 16 } }
                                }
                            }
                            button { onclick: move |_| popup.set(Some(Popup::Create)), Icon { glyph: Glyph::Plus, size: 18 } {cap(&t!("{0} oluştur", "create a {0}", w.base))} }
                            button { onclick: move |_| popup.set(Some(Popup::Join)), Icon { glyph: Glyph::Door, size: 18 } {cap(&t!("{0} katıl", "join a {0}", w.dat))} }
                        }
                    }
                }
                Link { class: rail_class(!matches!(route, Route::FriendsPage {})), to: Route::Home {},
                    Icon { glyph: Glyph::Home } {ts!("Ana sayfa", "Home")}
                    CountBadge { count: store.unread_total(), label: ts!("okunmamış DM ya da anma", "unread DMs or mentions") }
                }
                Link { class: rail_class(matches!(route, Route::FriendsPage {})), to: Route::FriendsPage {},
                    Icon { glyph: Glyph::People } {ts!("Kişiler", "People")}
                    if incoming > 0 { span { class: "badge", title: ts!("Bekleyen arkadaşlık isteği", "Pending friend requests"), "{incoming}" } }
                }
                ThreadsButton { class: "rail-link" }
                SavedButton { class: "rail-link" }
                div { class: "rail-space" }
                Link { class: "rail-link", to: Route::Settings {}, title: ts!("Ayarlar", "Settings"), Icon { glyph: Glyph::Gear } {ts!("Ayarlar", "Settings")} }
                div { class: "user-panel",
                    button { class: "user-panel-main", title: ts!("Durumunu değiştir", "Change your status"), aria_expanded: popup() == Some(Popup::Status),
                        onclick: move |_| popup.set(Some(Popup::Status)),
                        Avatar { name: me.name().to_string(), url: me.avatar_url.clone(), size: 38, presence: presence_of(me.status) }
                    }
                    if popup() == Some(Popup::Status) {
                        Menu { label: ts!("Durum", "Status"), on_close: close,
                            div { class: "menu-title", strong { "{me.name()}" } small { class: "muted", "@{me.username}" } }
                            StatusPicker { on_done: close }
                        }
                    }
                }
            }
            div { class: "shell-content",
                if *store.connection.read() == Connection::Reconnecting {
                    div { class: "connection-banner", role: "status", {ts!("Bağlantı koptu, yeniden bağlanılıyor...", "Connection lost, reconnecting...")} }
                }
                Outlet::<Route> {}
            }
        }
        match popup() {
            Some(Popup::Create) => rsx! { CreateServerModal { on_close: close } },
            Some(Popup::Join) => rsx! { JoinServerModal { on_close: close } },
            _ => rsx! {},
        }
    }
}

/// Ana sayfa, kişiler ve DM'ler. Kenar çubuğunda son çalışma alanı durur.
#[component]
pub fn HomeLayout() -> Element {
    let store = use_store();
    let route = use_route::<Route>();
    let dialog = use_signal(|| None::<Dialog>);
    let current = store.current_server();
    use_effect(use_reactive!(|current| {
        if let Some(id) = current {
            if !store.details.read().contains_key(&id) {
                store.ensure_server(id);
            }
        }
    }));
    let server = current.and_then(|id| store.details.read().get(&id).cloned());
    let rights = current.map(|id| store.rights(id)).unwrap_or_default();
    let active = match route {
        Route::DmPage { id } => Some(id),
        _ => None,
    };

    rsx! {
        div { class: if matches!(route, Route::Home {}) { "panes" } else { "panes open" },
            Sidebar { server: server.clone(), active, rights, dialog }
            section { class: "channel-view", Outlet::<Route> {} }
        }
        if let Some(server) = server { ServerDialogs { server, dialog } }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Details {
    About,
    Members,
}

#[component]
pub fn ServerView(
    server: ServerDetail,
    members: Vec<Member>,
    active: Option<Channel>,
    rights: Rights,
    dialog: Signal<Option<Dialog>>,
) -> Element {
    let mut details = use_signal(|| None::<Details>);
    rsx! {
        div { class: "panes open",
            Sidebar { server: server.clone(), active: super::channel_id(&active), rights, dialog }
            section { class: "channel-view",
                match active.clone() {
                    // key: kanal değişince yazma kutusu dahil her şey sıfırlansın.
                    Some(c) => rsx! {
                        div { key: "{c.id}", class: "channel-content",
                            header { class: "channel-header",
                                Link { class: "icon-button back-link", to: Route::Home {}, title: ts!("Kanallara dön", "Back to channels"), Icon { glyph: Glyph::Back } }
                                button { class: "header-person", title: ts!("Kanal ayrıntıları", "Channel details"), onclick: move |_| details.set(Some(Details::About)),
                                    Icon { glyph: channel_glyph(c.kind), size: 18 }
                                    h2 { "{c.name}" }
                                    Icon { glyph: Glyph::Chevron, size: 14 }
                                }
                                if let Some(topic) = &c.topic { span { class: "muted topic", title: "{topic}", "{topic}" } }
                                HeaderTools {}
                                button { class: "member-stack", title: ts!("Üyeleri göster", "Show members"), onclick: move |_| details.set(Some(Details::Members)),
                                    for m in members.iter().take(3) {
                                        Avatar { key: "{m.user.id}", name: m.name().to_string(), url: m.user.avatar_url.clone(), size: 24 }
                                    }
                                    span { "{members.len()}" }
                                }
                            }
                            ChannelChat { channel: c.clone() }
                        }
                    },
                    None => rsx! { div { class: "pane-message muted", {ts!("Bir kanal seç.", "Pick a channel.")} } },
                }
            }
            if let (Some(tab), Some(c)) = (details(), active) {
                aside { class: "details-pane", aria_label: ts!("Kanal ayrıntıları", "Channel details"),
                    header { class: "channel-header",
                        h2 { {ts!("Ayrıntılar", "Details")} }
                        small { class: "muted", "#{c.name}" }
                        button { class: "icon-button", title: ts!("Kapat", "Close"), onclick: move |_| details.set(None), Icon { glyph: Glyph::Close } }
                    }
                    div { class: "details-tabs", role: "tablist",
                        for (t, label) in [(Details::About, ts!("Hakkında", "About").to_string()), (Details::Members, t!("Üyeler {}", "Members {}", members.len()))] {
                            button { key: "{label}", role: "tab", aria_selected: tab == t, class: if tab == t { "active" },
                                onclick: move |_| details.set(Some(t)), "{label}" }
                        }
                    }
                    div { class: "details-body",
                        match tab {
                            Details::About => rsx! { About { server, channel: c, rights, dialog } },
                            Details::Members => rsx! { MemberGroups { server_id: server.id, members } },
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn About(server: ServerDetail, channel: Channel, rights: Rights, dialog: Signal<Option<Dialog>>) -> Element {
    let w = use_words();
    let category = server.categories.iter().find(|c| Some(c.id) == channel.category_id).map(|c| c.name.clone());
    rsx! {
        dl { class: "details-list",
            dt { {ts!("Konu", "Topic")} }
            dd { class: "pre-wrap", {channel.topic.clone().unwrap_or_else(|| ts!("Konu eklenmemiş", "No topic").into())} }
            dt { {ts!("Tür", "Type")} }
            dd { "{channel.kind.label()}" }
            if let Some(category) = category { dt { {ts!("Bölüm", "Section")} } dd { "{category}" } }
            dt { "{cap(w.base)}" }
            dd { "{server.name}" }
        }
        if rights.can(Perm::CreateInvite) {
            button { onclick: move |_| dialog.set(Some(Dialog::Invite)), Icon { glyph: Glyph::Invite, size: 18 } {ts!("Kişi davet et", "Invite people")} }
        }
        if rights.can(Perm::ManageChannels) {
            button { onclick: move |_| dialog.set(Some(Dialog::EditChannel(channel.clone()))), Icon { glyph: Glyph::Pencil, size: 18 } {ts!("Kanalı düzenle", "Edit channel")} }
        }
    }
}

/// Ayarlar, ekranın ortasında bir pencerede. Dışına tıklamak ya da Esc kapatır.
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
            onclick: move |_| on_close.call(()),
            div { class: "settings-window", role: "dialog", aria_label: "{title}", onclick: move |e| e.stop_propagation(),
                header {
                    h1 { "{title}" }
                    button { class: "icon-button settings-close", title: ts!("Kapat (Esc)", "Close (Esc)"), onclick: move |_| on_close.call(()), Icon { glyph: Glyph::Close } }
                }
                div { class: "settings-columns",
                    nav { class: "settings-nav", aria_label: "{title}",
                        for (i, t) in tabs.iter().enumerate() {
                            button { key: "{t.label}", class: if i == active { "active" }, onclick: move |_| on_select.call(i),
                                Icon { glyph: t.glyph, size: 18 } "{t.label}" }
                        }
                    }
                    main { class: "settings-scroll", div { class: "settings-content", {children} } }
                }
            }
        }
    }
}
