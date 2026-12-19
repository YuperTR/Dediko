//! Birden fazla düzenin kullandığı parçalar.

use shared::ts;
use dioxus::prelude::*;
use shared::{t, Member, Perm, Presence};
use uuid::Uuid;

use super::{cap, use_words};
use crate::{
    Route,
    components::{Avatar, Glyph, Icon, Menu},
    pages::{Dialog, ProfileModal},
    store::{Rights, use_store},
};

/// Sunucu adına tıklayınca açılan menü.
#[component]
pub fn ServerMenu(server_id: Uuid, rights: Rights, dialog: Signal<Option<Dialog>>, on_close: EventHandler<()>) -> Element {
    let w = use_words();
    let nav = navigator();
    let mut open = move |d: Dialog| {
        on_close.call(());
        dialog.set(Some(d));
    };
    rsx! {
        Menu { label: t!("{0} menüsü", "{0} menu", cap(w.base)), on_close,
            if rights.can(Perm::CreateInvite) {
                button { onclick: move |_| open(Dialog::Invite), Icon { glyph: Glyph::Invite, size: 18 } {ts!("Davet et", "Invite people")} }
            }
            if rights.can(Perm::ManageChannels) {
                button { onclick: move |_| open(Dialog::CreateChannel(None)), Icon { glyph: Glyph::Plus, size: 18 } {ts!("Kanal oluştur", "Create channel")} }
                button { onclick: move |_| open(Dialog::CreateCategory), Icon { glyph: Glyph::Folder, size: 18 } {ts!("Kategori oluştur", "Create category")} }
            }
            button { onclick: move |_| open(Dialog::Notifications), Icon { glyph: Glyph::Bell, size: 18 } {t!("Bildirimler", "Notifications")} }
            button { onclick: move |_| { nav.push(Route::ServerSettingsPage { id: server_id }); },
                Icon { glyph: if rights.has_settings() { Glyph::Gear } else { Glyph::Door }, size: 18 }
                if rights.has_settings() { {t!("{0} ayarları", "{0} settings", cap(w.base))} } else { {cap(&t!("{0} ayrıl", "leave {0}", w.abl))} }
            }
        }
    }
}

/// Çevrimiçi ve çevrimdışı diye ayrılmış üyeler. Tıklayınca profil açılır.
#[component]
pub fn MemberGroups(server_id: Uuid, members: Vec<Member>) -> Element {
    let w = use_words();
    let store = use_store();
    // Id tutulur ki pencere açıkken profil değişirse güncel hali görünsün.
    let mut profile = use_signal(|| None::<Uuid>);
    let selected = members.iter().find(|m| Some(m.user.id) == profile()).map(|m| m.user.clone());
    let (online, offline): (Vec<_>, Vec<_>) = members.into_iter().partition(|m| m.user.presence != Presence::Offline);

    rsx! {
        for (label, group) in [(ts!("Çevrimiçi", "Online"), online), (ts!("Çevrimdışı", "Offline"), offline)] {
            if !group.is_empty() {
                section { key: "{label}", class: "member-group",
                    h3 { class: "muted", "{label} — {group.len()}" }
                    for m in group {
                        button { key: "{m.user.id}", title: ts!("Profili aç", "Open profile"),
                            class: if m.user.presence == Presence::Offline { "member offline" } else { "member" },
                            onclick: move |_| profile.set(Some(m.user.id)),
                            Avatar { name: m.name().to_string(), url: m.user.avatar_url.clone(), size: 32, presence: m.user.presence }
                            div { class: "member-text",
                                span { class: "member-name",
                                    RoleName { style: store.role_style(Some(server_id), m.user.id), name: m.name().to_string() }
                                    if m.standing.is_owner {
                                        span { class: "owner-badge", title: t!("{0} sahibi", "{0} owner", cap(w.base)), Icon { glyph: Glyph::Crown, size: 14 } }
                                    }
                                    if m.standing.is_silenced(chrono::Utc::now()) {
                                        span { class: "muted-badge", title: ts!("Susturuldu", "Muted"), Icon { glyph: Glyph::Muted, size: 14 } }
                                    }
                                }
                                if let Some(cs) = &m.user.custom_status { small { class: "muted ellipsis", "{cs}" } }
                            }
                        }
                    }
                }
            }
        }
        if let Some(user) = selected {
            ProfileModal { user, server_id, on_close: move |_| profile.set(None) }
        }
    }
}

/// Üyenin adı, rolü varsa onun renginde (`Store::role_style`).
#[component]
pub fn RoleName(style: Option<String>, name: String) -> Element {
    rsx! {
        span { class: if style.is_some() { "role-color" }, style, "{name}" }
    }
}
