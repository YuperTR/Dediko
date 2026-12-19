//! Sohbet düzeni (WhatsApp tarzı): solda sohbet listesi, sağda balonlu mesajlar.
//! Dar ekranda ikisinden biri görünür. Sunucuya burada "topluluk" denir.
//! Stiller: `assets/chat.css`.

mod list;

use dioxus::prelude::*;
use shared::{Channel, Member, Message, Perm, ServerDetail};

use super::{MemberGroups, SettingsTab, cap, use_words};
use crate::{
    Route,
    components::{Avatar, Glyph, Icon, ServerIcon, local_time, name_hue},
    pages::{ChannelChat, Dialog, HeaderTools, MessageActions, MessageContent, Reactions, ReplyQuote, channel_glyph},
    session::use_session,
    store::{Connection, Rights, use_store},
};

use list::{ChannelList, ChatList, NavTab, SidePane};

#[component]
pub fn Shell() -> Element {
    let store = use_store();
    rsx! {
        div { class: "shell",
            if *store.connection.read() == Connection::Reconnecting {
                div { class: "connection-banner", role: "status", "Bağlantı koptu, yeniden bağlanılıyor..." }
            }
            Outlet::<Route> {}
        }
    }
}

/// Sohbetler ve kişiler. Kişiler sayfası sol panelde açılır.
#[component]
pub fn HomeLayout() -> Element {
    let route = use_route::<Route>();
    let contacts = matches!(route, Route::FriendsPage {});
    let active = match route {
        Route::DmPage { id } => Some(id),
        _ => None,
    };
    rsx! {
        div { class: if active.is_some() { "panes open" } else { "panes" },
            if contacts {
                SidePane { tab: NavTab::Contacts, Outlet::<Route> {} }
                section { class: "channel-view",
                    div { class: "pane-message muted",
                        Icon { glyph: Glyph::People, size: 48 }
                        "Yazışmak için bir kişi seç."
                    }
                }
            } else {
                SidePane { tab: NavTab::Chats, ChatList { active } }
                section { class: "channel-view", Outlet::<Route> {} }
            }
        }
    }
}

/// Topluluğun içi: solda kanalları, sağda seçili kanal.
#[component]
pub fn ServerView(
    server: ServerDetail,
    members: Vec<Member>,
    active: Option<Channel>,
    rights: Rights,
    dialog: Signal<Option<Dialog>>,
) -> Element {
    let w = use_words();
    let mut info = use_signal(|| false);
    let id = server.id;
    let member_count = members.len();

    rsx! {
        div { class: if active.is_some() { "panes open" } else { "panes" },
            SidePane { tab: NavTab::Chats,
                ChannelList { server: server.clone(), active: super::channel_id(&active), rights, dialog }
            }
            section { class: "channel-view",
                match active.clone() {
                    // key: kanal değişince yazma kutusu dahil her şey sıfırlansın.
                    Some(c) => rsx! {
                        div { key: "{c.id}", class: "channel-content",
                            header { class: "channel-header",
                                Link { class: "icon-button back-link", to: Route::ServerPage { id }, title: "Kanallara dön",
                                    Icon { glyph: Glyph::Back }
                                }
                                button { class: "header-person", title: "{cap(w.base)} bilgisi", aria_expanded: info(),
                                    onclick: move |_| info.toggle(),
                                    div { class: "channel-avatar", Icon { glyph: channel_glyph(c.kind) } }
                                    div { class: "member-text",
                                        h2 { "{c.name}" }
                                        small { class: "muted ellipsis", "{server.name} · {member_count} üye" }
                                    }
                                }
                                HeaderTools {}
                            }
                            ChannelChat { channel: c.clone() }
                        }
                    },
                    None => rsx! {
                        div { class: "pane-message muted",
                            ServerIcon { name: server.name.clone(), url: server.icon_url.clone(), size: 72 }
                            h2 { "{server.name}" }
                            "Mesajları görmek için bir kanal seç."
                        }
                    },
                }
            }
            if info() && active.is_some() {
                aside { class: "info-pane", aria_label: "{cap(w.base)} bilgisi",
                    header { class: "channel-header",
                        button { class: "icon-button", title: "Kapat", onclick: move |_| info.set(false), Icon { glyph: Glyph::Close } }
                        h2 { "{cap(w.base)} bilgisi" }
                    }
                    div { class: "info-body",
                        div { class: "info-hero",
                            ServerIcon { name: server.name.clone(), url: server.icon_url.clone(), size: 96 }
                            h2 { "{server.name}" }
                            p { class: "muted", "{member_count} üye" }
                        }
                        if let Some((name, topic)) = active.as_ref().and_then(|c| Some((&c.name, c.topic.as_ref()?))) {
                            section { h3 { class: "muted", "#{name} konusu" } p { class: "pre-wrap", "{topic}" } }
                        }
                        if rights.can(Perm::CreateInvite) {
                            button { class: "info-action", onclick: move |_| dialog.set(Some(Dialog::Invite)),
                                Icon { glyph: Glyph::Invite } "Davet bağlantısı paylaş"
                            }
                        }
                        Link { class: "button info-action", to: Route::ServerSettingsPage { id },
                            Icon { glyph: if rights.has_settings() { Glyph::Gear } else { Glyph::Door } }
                            if rights.has_settings() { "{cap(w.base)} ayarları" } else { "{cap(w.abl)} ayrıl" }
                        }
                        MemberGroups { server_id: id, members }
                    }
                }
            }
        }
    }
}

/// Mesaj balonu. Saat balonun içindedir; yazarın adı sadece kanallarda görünür.
#[component]
pub fn MessageRow(message: Message, grouped: bool, mine: bool, show_author: bool) -> Element {
    let name = message.author.name().to_string();
    let full_time = local_time(message.created_at, "%d.%m.%Y %H:%M");
    let with_author = show_author && !mine;
    let role = use_store().role_style(message.server_id, message.author.id);
    let session = use_session();
    let mentioned = session.read().me().is_some_and(|me| message.mentions(me.id));
    let class =
        super::message_class(&[(grouped, "grouped"), (mine, "mine"), (with_author, "with-author"), (mentioned, "mentioned")]);

    rsx! {
        article { class, id: "m-{message.id}",
            if with_author {
                div { class: "message-gutter",
                    if !grouped { Avatar { name: name.clone(), url: message.author.avatar_url.clone(), size: 30 } }
                }
            }
            div { class: "message-body",
                if with_author && !grouped {
                    span { class: if role.is_some() { "message-author role-color" } else { "message-author" },
                        style: "--hue: {name_hue(&name)}; {role.clone().unwrap_or_default()}", "{name}" }
                }
                if let Some(reply) = message.reply.clone() { ReplyQuote { reply } }
                MessageContent { message: message.clone() }
                span { class: "bubble-meta",
                    time { title: "{full_time}", {local_time(message.created_at, "%H:%M")} }
                    if mine { span { title: "Gönderildi", Icon { glyph: Glyph::Check, size: 14 } } }
                }
                Reactions { message: message.clone() }
            }
            MessageActions { message: message.clone(), mine }
        }
    }
}

/// Ayarlar: solda bölüm listesi, sağda içerik. Dar ekranda önce liste, sonra bölüm.
#[component]
pub fn SettingsFrame(
    title: String,
    hero: Element,
    tabs: Vec<SettingsTab>,
    active: usize,
    on_select: EventHandler<usize>,
    on_close: EventHandler<()>,
    children: Element,
) -> Element {
    // Sadece dar ekranda anlamlı: bölümün içinde miyiz?
    let mut open = use_signal(|| false);
    rsx! {
        div { class: if open() { "panes settings-frame open" } else { "panes settings-frame" }, tabindex: "-1",
            // Esc'in çalışması için odak bu ekranda olmalı.
            onmounted: move |e| async move { let _ = e.set_focus(true).await; },
            onkeydown: move |e| if e.key() == Key::Escape { on_close.call(()) },
            aside { class: "side-pane",
                header { class: "side-header",
                    button { class: "icon-button settings-close", title: "Geri (Esc)", onclick: move |_| on_close.call(()),
                        Icon { glyph: Glyph::Back }
                    }
                    h1 { "{title}" }
                }
                div { class: "settings-hero", {hero} }
                nav { class: "settings-nav", aria_label: "{title}",
                    for (i, t) in tabs.iter().enumerate() {
                        button { key: "{t.label}", class: if i == active { "chat-row active" } else { "chat-row" },
                            onclick: move |_| { on_select.call(i); open.set(true) },
                            Icon { glyph: t.glyph, size: 22 }
                            div { class: "member-text",
                                span { class: "member-name", "{t.label}" }
                                small { class: "muted ellipsis", "{t.detail}" }
                            }
                        }
                    }
                }
            }
            main { class: "channel-view",
                header { class: "channel-header",
                    button { class: "icon-button back-link", title: "Bölümlere dön", onclick: move |_| open.set(false),
                        Icon { glyph: Glyph::Back }
                    }
                    h2 { {tabs.get(active).map(|t| t.label.clone())} }
                }
                div { class: "settings-scroll", div { class: "settings-content", {children} } }
            }
        }
    }
}
