//! Üye yönetimi: roller, susturma, atma, yasaklama. Profil penceresinde ve ayarlarda.

use chrono::Utc;
use dioxus::prelude::*;
use shared::{Perm, search_key};
use uuid::Uuid;

use super::{roles::RoleDot, social::ProfileModal};
use crate::{
    api,
    components::{Avatar, ErrorBox, Glyph, Icon, local_time},
    layouts::{RoleName, use_words},
    session::use_session,
    store::{Event, use_store},
};

/// Susturma seçenekleri (dakika); boş: süresiz.
const DURATIONS: &[(&str, &str)] = &[("5", "5 dakika"), ("60", "1 saat"), ("1440", "1 gün"), ("10080", "1 hafta"), ("", "Süresiz")];

/// Bir üyenin rolleri ve ona yapabileceğim işlemler. Yetkim yoksa sadece roller görünür.
#[component]
pub fn MemberAdmin(server_id: Uuid, user_id: Uuid, name: String) -> Element {
    let store = use_store();
    let session = use_session();
    let w = use_words();
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let mut minutes = use_signal(|| "60".to_string());
    let mut confirm_kick = use_signal(|| false);
    // Yasaklama formu açıksa yazılan sebep.
    let mut ban_reason = use_signal(|| None::<String>);

    let (Some(target), Some(mine)) = (store.standing(server_id, user_id), store.my_standing(server_id)) else { return rsx! {} };
    let roles = store.details.read().get(&server_id).map(|d| d.roles.clone()).unwrap_or_default();
    let rights = store.rights(server_id);
    let is_me = session.read().me().is_some_and(|m| m.id == user_id);
    let outranks = !is_me && mine.outranks(&target, &roles);

    let assignable = |r: &shared::Role| rights.can(Perm::ManageRoles) && r.position < mine.top(&roles) && rights.contains(r.permissions);
    let held: Vec<_> = roles.iter().filter(|r| target.roles.contains(&r.id)).map(|r| (r.clone(), assignable(r))).collect();
    let free: Vec<_> = roles.iter().filter(|r| !r.is_default() && !target.roles.contains(&r.id) && assignable(r)).cloned().collect();

    // Üyenin yeni halini döndüren istekler.
    let mut update = move |request: std::pin::Pin<Box<dyn Future<Output = api::ApiResult<shared::Member>>>>| {
        busy.set(true);
        spawn(async move {
            match request.await {
                Ok(member) => {
                    error.set(None);
                    store.apply(Event::MemberUpdated { server_id, member });
                }
                Err(e) => error.set(Some(e.message)),
            }
            busy.set(false);
        });
    };
    // Üyeyi sunucudan çıkaran istekler.
    let mut remove = move |request: std::pin::Pin<Box<dyn Future<Output = api::ApiResult<()>>>>| {
        busy.set(true);
        spawn(async move {
            match request.await {
                Ok(()) => store.apply(Event::MemberLeft { server_id, user_id }),
                Err(e) => {
                    error.set(Some(e.message));
                    busy.set(false);
                }
            }
        });
    };
    let silenced = target.is_silenced(Utc::now());

    rsx! {
        if !held.is_empty() || !free.is_empty() {
            section { class: "member-roles",
                h3 { "Roller" }
                div { class: "role-chips",
                    for (r, removable) in held {
                        span { key: "{r.id}", class: "role-chip",
                            RoleDot { color: r.color.clone() }
                            "{r.name}"
                            if removable {
                                button { class: "icon-button", title: "{r.name} rolünü al", disabled: busy(),
                                    onclick: move |_| update(Box::pin(api::set_member_role(server_id, user_id, r.id, false))),
                                    Icon { glyph: Glyph::Close, size: 12 } }
                            }
                        }
                    }
                    if !free.is_empty() {
                        select { key: "{target.roles.len()}", class: "role-add", aria_label: "Rol ver", disabled: busy(),
                            onchange: move |e| if let Ok(id) = e.value().parse() { update(Box::pin(api::set_member_role(server_id, user_id, id, true))) },
                            option { value: "", selected: true, "+ Rol ver" }
                            for r in free { option { key: "{r.id}", value: "{r.id}", "{r.name}" } }
                        }
                    }
                }
            }
        }
        if silenced {
            p { class: "hint row",
                Icon { glyph: Glyph::Muted, size: 16 }
                match target.timeout_until {
                    Some(t) if !target.muted => format!("Zaman aşımında: {} tarihine kadar yazamaz.", local_time(t, "%d.%m.%Y %H:%M")),
                    _ => "Susturuldu: yazamaz.".to_string(),
                }
            }
        }
        if outranks && (rights.can(Perm::MuteMembers) || rights.can(Perm::KickMembers) || rights.can(Perm::BanMembers)) {
            section { class: "moderation",
                h3 { "Moderasyon" }
                div { class: "row",
                    if rights.can(Perm::MuteMembers) {
                        if silenced {
                            button { disabled: busy(), onclick: move |_| update(Box::pin(api::unmute(server_id, user_id))), "Susturmayı kaldır" }
                        } else {
                            select { aria_label: "Susturma süresi", onchange: move |e| minutes.set(e.value()),
                                for (v, l) in DURATIONS.iter().copied() { option { key: "{l}", value: v, selected: minutes() == v, "{l}" } }
                            }
                            button { disabled: busy(), onclick: move |_| { let m = minutes().parse().ok(); update(Box::pin(api::mute(server_id, user_id, m))) }, "Sustur" }
                        }
                    }
                    if rights.can(Perm::KickMembers) {
                        button { class: "danger", disabled: busy(),
                            onclick: move |_| if confirm_kick() { remove(Box::pin(api::kick(server_id, user_id))) } else { confirm_kick.set(true) },
                            if confirm_kick() { "Emin misin? At" } else { "At" } }
                    }
                    if rights.can(Perm::BanMembers) && ban_reason().is_none() {
                        button { class: "danger", disabled: busy(), onclick: move |_| ban_reason.set(Some(String::new())), "Yasakla" }
                    }
                }
                if let Some(reason) = ban_reason() {
                    form { class: "stack", onsubmit: move |e: FormEvent| { e.prevent_default(); remove(Box::pin(api::ban(server_id, user_id, ban_reason().unwrap_or_default()))) },
                        label { "{name} bu {w.dat} bir daha katılamaz. Sebep (isteğe bağlı)"
                            input { value: "{reason}", maxlength: 300, autofocus: true, oninput: move |e| ban_reason.set(Some(e.value())) }
                        }
                        div { class: "row",
                            button { class: "danger", r#type: "submit", disabled: busy(), "Yasakla" }
                            button { r#type: "button", onclick: move |_| ban_reason.set(None), "Vazgeç" }
                        }
                    }
                }
            }
        }
        ErrorBox { message: error() }
    }
}

/// Ayarlardaki "Üyeler" bölümü. Bir üyeye tıklayınca profili ve işlemler açılır.
#[component]
pub fn MemberSettings(server_id: Uuid) -> Element {
    let store = use_store();
    let mut query = use_signal(String::new);
    let mut profile = use_signal(|| None::<Uuid>);
    let members = store.members.read().get(&server_id).cloned().unwrap_or_default();
    let roles = store.details.read().get(&server_id).map(|d| d.roles.clone()).unwrap_or_default();
    let selected = members.iter().find(|m| Some(m.user.id) == profile()).map(|m| m.user.clone());
    let q = search_key(query().trim());
    let list: Vec<_> =
        members.iter().filter(|m| search_key(m.name()).contains(&q) || search_key(&m.user.username).contains(&q)).cloned().collect();

    rsx! {
        section { class: "card",
            h3 { "Üyeler ({members.len()})" }
            input { value: "{query}", placeholder: "Üye ara", aria_label: "Üye ara", oninput: move |e| query.set(e.value()) }
            div { class: "role-list",
                for m in list {
                    button { key: "{m.user.id}", class: "member", title: "Üyeyi yönet", onclick: move |_| profile.set(Some(m.user.id)),
                        Avatar { name: m.name().to_string(), url: m.user.avatar_url.clone(), size: 36 }
                        div { class: "member-text",
                            span { class: "member-name",
                                RoleName { style: store.role_style(Some(server_id), m.user.id), name: m.name().to_string() }
                                if m.standing.is_owner { span { class: "owner-badge", title: "Sahibi", Icon { glyph: Glyph::Crown, size: 14 } } }
                                if m.standing.is_silenced(Utc::now()) { span { class: "muted-badge", title: "Susturuldu", Icon { glyph: Glyph::Muted, size: 14 } } }
                            }
                            small { class: "muted", "@{m.user.username}" }
                        }
                        span { class: "role-chips",
                            for r in roles.iter().filter(|r| m.standing.roles.contains(&r.id)) {
                                span { key: "{r.id}", class: "role-chip", RoleDot { color: r.color.clone() } "{r.name}" }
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

/// Ayarlardaki "Yasaklılar" bölümü.
#[component]
pub fn BanSettings(server_id: Uuid) -> Element {
    let mut bans = use_resource(use_reactive!(|server_id| async move { api::bans(server_id).await }));
    let mut error = use_signal(|| None::<String>);
    rsx! {
        section { class: "card",
            h3 { "Yasaklılar" }
            ErrorBox { message: error() }
            match &*bans.read() {
                None => rsx! { p { class: "muted", "Yükleniyor..." } },
                Some(Err(e)) => rsx! { ErrorBox { message: Some(e.message.clone()) } },
                Some(Ok(list)) if list.is_empty() => rsx! { p { class: "muted", "Yasaklı kimse yok." } },
                Some(Ok(list)) => rsx! {
                    for b in list.iter().cloned() {
                        div { key: "{b.user.id}", class: "ban-row",
                            Avatar { name: b.user.name().to_string(), url: b.user.avatar_url.clone(), size: 36 }
                            div { class: "member-text",
                                span { class: "member-name", "{b.user.name()} " small { class: "muted", "@{b.user.username}" } }
                                small { class: "muted",
                                    {local_time(b.created_at, "%d.%m.%Y")}
                                    if let Some(by) = &b.banned_by { " · Yasaklayan: {by}" }
                                }
                                if !b.reason.is_empty() { small { "Sebep: {b.reason}" } }
                            }
                            button { onclick: move |_| { spawn(async move {
                                match api::unban(server_id, b.user.id).await {
                                    Ok(()) => { error.set(None); bans.restart() }
                                    Err(e) => error.set(Some(e.message)),
                                }
                            }); }, "Yasağı kaldır" }
                        }
                    }
                },
            }
        }
    }
}
