//! Roller: ayarlardaki rol listesi ve düzenleyici, kanal pencerelerindeki izinler.

use shared::t;
use shared::ts;
use dioxus::prelude::*;
use shared::{ChannelKind, CreateRole, Override, Perm, Permissions, Role, ServerDetail, UpdateRole};
use uuid::Uuid;

use crate::{
    api,
    components::{ErrorBox, Glyph, Icon},
    layouts::{Words, use_words},
    store::{Event, use_store},
};

/// Hazır rol renkleri; açık ve koyu temada okunur.
const COLORS: &[&str] = &["#e5484d", "#e8833a", "#e0b12f", "#4caf6e", "#2fa89a", "#3d9be0", "#6f7fe8", "#a36be0", "#e067a8", "#8b95a5"];

/// İznin ayarlarda görünen adı ve açıklaması.
fn describe(p: Perm, w: Words) -> (String, String) {
    let s = |a: &str, b: &str| (a.to_string(), b.to_string());
    match p {
        Perm::Administrator => s(ts!("Yönetici", "Administrator"), ts!("Bütün izinler ve bütün kanallar. Sadece güvendiğin kişilere ver.", "Every permission and channel. Only give this to people you trust.")),
        Perm::ManageServer => (t!("{} yönet", "Manage {}", crate::layouts::cap(w.acc)), ts!("Adı ve ikonu değiştirir, davetleri görür ve siler.", "Change the name and icon, see and delete invites.").into()),
        Perm::ManageRoles => s(ts!("Rolleri yönet", "Manage roles"), ts!("Kendi rolünün altındaki rolleri düzenler ve üyelere verir.", "Edit roles below their own and give them to members.")),
        Perm::ManageChannels => s(ts!("Kanalları yönet", "Manage channels"), ts!("Kanal ve kategori oluşturur, düzenler, siler.", "Create, edit and delete channels and categories.")),
        Perm::KickMembers => s(ts!("Üyeleri at", "Kick members"), ts!("Atılan kişi yeni bir davetle geri dönebilir.", "Kicked members can return with a new invite.")),
        Perm::BanMembers => s(ts!("Üyeleri yasakla", "Ban members"), ts!("Yasaklanan kişi geri dönemez.", "Banned members can't return.")),
        Perm::MuteMembers => s(ts!("Üyeleri sustur", "Mute members"), ts!("Süresiz susturma ve zaman aşımı.", "Mutes and timeouts.")),
        Perm::CreateInvite => s(ts!("Davet oluştur", "Create invites"), ts!("Yeni kişiler davet eder.", "Invite new people.")),
        Perm::ViewChannels => s(ts!("Kanalları gör", "View channels"), ts!("Kanalları ve mesajları okur.", "Read channels and messages.")),
        Perm::SendMessages => s(ts!("Mesaj gönder", "Send messages"), ts!("Metin kanallarına yazar.", "Write in text channels.")),
        Perm::AttachFiles => s(ts!("Dosya ekle", "Attach file"), ts!("Resim ve dosya gönderir.", "Send images and files.")),
        Perm::AddReactions => s(ts!("Tepki ver", "Add reactions"), ts!("Mesajlara emoji ile tepki verir.", "React to messages with emoji.")),
        Perm::MentionEveryone => s(ts!("@herkes ve rolleri an", "Mention @herkes and roles"), ts!("Herkese ya da bir roldeki herkese haber verir.", "Notify everyone, or everyone with a role.")),
        Perm::ManageMessages => s(ts!("Mesajları yönet", "Manage messages"), ts!("Başkalarının mesajlarını siler.", "Delete and pin other people's messages.")),
        Perm::PublishAnnouncements => s(ts!("Duyuru yayınla", "Publish announcements"), ts!("Duyuru kanallarına yazar.", "Write in announcement channels.")),
    }
}

/// Ayarlardaki "Roller" bölümü: liste ya da seçili rolün düzenleyicisi.
#[component]
pub fn RoleSettings(server: ServerDetail) -> Element {
    let store = use_store();
    let mut selected = use_signal(|| None::<Uuid>);
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let server_id = server.id;
    let top = store.my_standing(server_id).map_or(0, |s| s.top(&server.roles));

    if let Some(role) = server.roles.iter().find(|r| Some(r.id) == selected()).cloned() {
        return rsx! {
            RoleEditor { key: "{role.id}", editable: role.position < top, role, on_close: move |_| selected.set(None) }
        };
    }

    let custom: Vec<Role> = server.roles.iter().filter(|r| !r.is_default()).cloned().collect();
    let order: Vec<Uuid> = custom.iter().map(|r| r.id).collect();
    let members = store.members.read();
    let count = |role: Uuid| members.get(&server_id).map_or(0, |l| l.iter().filter(|m| m.standing.roles.contains(&role)).count());
    let total = members.get(&server_id).map_or(0, Vec::len);

    let create = move |_| {
        busy.set(true);
        // Aynı adda rol olamaz; boş bir ad bul.
        let names: Vec<String> = store.details.peek().get(&server_id).map(|d| d.roles.iter().map(Role::handle).collect()).unwrap_or_default();
        let name = std::iter::once(ts!("Yeni rol", "New role").to_string())
            .chain((2..).map(|i| t!("Yeni rol {i}", "New role {i}")))
            .find(|n| !names.contains(&shared::role_handle(n)))
            .unwrap_or_default();
        spawn(async move {
            match api::create_role(server_id, &CreateRole { name, color: None, permissions: Permissions::NONE }).await {
                Ok(role) => {
                    let id = role.id;
                    // Liste WebSocket'ten de gelir; düzenleyici hemen açılsın.
                    let known = store.details.peek().get(&server_id).map(|d| d.roles.clone()).unwrap_or_default();
                    if !known.iter().any(|r| r.id == id) {
                        let mut roles = known;
                        for r in roles.iter_mut().filter(|r| !r.is_default()) {
                            r.position += 1;
                        }
                        roles.push(role);
                        roles.sort_by_key(|r| std::cmp::Reverse(r.position));
                        store.apply(Event::RolesUpdated { server_id, roles });
                    }
                    error.set(None);
                    selected.set(Some(id));
                }
                Err(e) => error.set(Some(e.message)),
            }
            busy.set(false);
        });
    };
    let mut swap = move |order: &[Uuid], a: usize, b: usize| {
        let mut ids = order.to_vec();
        ids.swap(a, b);
        busy.set(true);
        spawn(async move {
            match api::reorder_roles(server_id, ids).await {
                Ok(roles) => {
                    error.set(None);
                    store.apply(Event::RolesUpdated { server_id, roles });
                }
                Err(e) => error.set(Some(e.message)),
            }
            busy.set(false);
        });
    };

    rsx! {
        section { class: "card",
            div { class: "row spread",
                h3 { {ts!("Roller", "Roles")} }
                button { class: "primary", disabled: busy(), onclick: create, Icon { glyph: Glyph::Plus, size: 16 } {ts!("Rol oluştur", "Create role")} }
            }
            p { class: "muted", {ts!("Üstteki rol, alttakileri yönetebilir. Adın rengi, rengi olan en üstteki rolden gelir.", "Higher roles can manage the ones below. A name's color comes from the highest role with a color.")} }
            ErrorBox { message: error() }
            div { class: "role-list",
                for (i, r) in custom.iter().cloned().enumerate() {
                    div { key: "{r.id}", class: "role-row",
                        button { class: "role-main", title: ts!("Rolü düzenle", "Edit role"), onclick: move |_| selected.set(Some(r.id)),
                            RoleDot { color: r.color.clone() }
                            span { class: "member-name", "{r.name}" }
                            small { class: "muted", {t!("{0} üye", "{0} members", count(r.id))} }
                            if r.position >= top { span { class: "muted", title: ts!("Bu rolü düzenleyemezsin", "You can't edit this role"), Icon { glyph: Glyph::Lock, size: 14 } } }
                        }
                        button { class: "icon-button move-up", title: ts!("Yukarı taşı", "Move up"), disabled: busy() || i == 0 || custom[i.max(1) - 1].position >= top || r.position >= top,
                            onclick: { let order = order.clone(); move |_| swap(&order, i, i - 1) }, Icon { glyph: Glyph::Chevron, size: 16 } }
                        button { class: "icon-button", title: ts!("Aşağı taşı", "Move down"), disabled: busy() || i + 1 == custom.len() || r.position >= top,
                            onclick: { let order = order.clone(); move |_| swap(&order, i, i + 1) }, Icon { glyph: Glyph::Chevron, size: 16 } }
                    }
                }
                div { class: "role-row",
                    button { class: "role-main", title: ts!("Rolü düzenle", "Edit role"), onclick: move |_| selected.set(Some(server_id)),
                        RoleDot { color: None }
                        span { class: "member-name", "@herkes" }
                        small { class: "muted", {t!("Bütün üyeler ({total})", "All members ({total})")} }
                    }
                }
            }
        }
    }
}

#[component]
pub fn RoleDot(color: Option<String>) -> Element {
    rsx! { span { class: "role-dot", style: color.map(|c| format!("--role: {c};")) } }
}

#[component]
fn RoleEditor(role: Role, editable: bool, on_close: EventHandler<()>) -> Element {
    let store = use_store();
    let w = use_words();
    let (id, server_id, is_default) = (role.id, role.server_id, role.is_default());
    let rights = store.rights(server_id);
    let mut name = use_signal(|| role.name.clone());
    let mut color = use_signal(|| role.color.clone());
    let mut permissions = use_signal(|| role.permissions);
    let mut error = use_signal(|| None::<String>);
    let mut saved = use_signal(|| false);
    let mut confirm_delete = use_signal(|| false);

    let save = move |evt: FormEvent| {
        evt.prevent_default();
        spawn(async move {
            let req = UpdateRole {
                name: (!is_default).then(|| name()),
                color: (!is_default).then(|| color()),
                permissions: Some(permissions()),
            };
            match api::update_role(id, &req).await {
                Ok(role) => {
                    name.set(role.name.clone());
                    let mut roles = store.details.peek().get(&server_id).map(|d| d.roles.clone()).unwrap_or_default();
                    if let Some(r) = roles.iter_mut().find(|r| r.id == id) {
                        *r = role;
                    }
                    store.apply(Event::RolesUpdated { server_id, roles });
                    error.set(None);
                    saved.set(true);
                }
                Err(e) => error.set(Some(e.message)),
            }
        });
    };
    let delete = move |_| {
        if !confirm_delete() {
            confirm_delete.set(true);
            return;
        }
        spawn(async move {
            match api::delete_role(id).await {
                Ok(()) => {
                    let mut roles = store.details.peek().get(&server_id).map(|d| d.roles.clone()).unwrap_or_default();
                    roles.retain(|r| r.id != id);
                    store.apply(Event::RolesUpdated { server_id, roles });
                    on_close.call(());
                }
                Err(e) => error.set(Some(e.message)),
            }
        });
    };

    rsx! {
        form { class: "card role-editor", onsubmit: save,
            div { class: "row",
                button { class: "icon-button", r#type: "button", title: ts!("Rollere dön", "Back to roles"), onclick: move |_| on_close.call(()), Icon { glyph: Glyph::Back } }
                RoleDot { color: color() }
                h3 { if is_default { "@herkes" } else { "{name}" } }
            }
            if !editable { p { class: "hint", {ts!("Bu rol seninkiyle aynı sırada ya da üstünde olduğu için değiştiremezsin.", "You can't change this role because it's at or above yours.")} } }
            if is_default {
                p { class: "muted", {ts!("Bütün üyelerde olan rol. Diğer roller buna izin ekler.", "Everyone has this role. Other roles add permissions on top.")} }
            } else {
                label { {ts!("Rol adı", "Role name")}
                    input { value: "{name}", maxlength: 50, disabled: !editable, oninput: move |e| { name.set(e.value()); saved.set(false) } }
                }
                fieldset { class: "color-picker", disabled: !editable,
                    legend { {ts!("Renk", "Color")} }
                    button { r#type: "button", class: if color().is_none() { "swatch none active" } else { "swatch none" }, title: ts!("Renk yok", "No color"),
                        onclick: move |_| { color.set(None); saved.set(false) } }
                    for c in COLORS.iter().copied() {
                        button { key: "{c}", r#type: "button", class: if color().as_deref() == Some(c) { "swatch active" } else { "swatch" },
                            style: "--role: {c};", title: "{c}", onclick: move |_| { color.set(Some(c.to_string())); saved.set(false) } }
                    }
                    input { r#type: "color", title: ts!("Başka renk", "Other color"), value: color().unwrap_or_else(|| "#8b95a5".into()),
                        oninput: move |e| { color.set(Some(e.value())); saved.set(false) } }
                }
            }
            fieldset { class: "permission-list", disabled: !editable,
                legend { {ts!("İzinler", "Permissions")} }
                for p in Perm::ALL.iter().copied() {
                    {
                        let (title, detail) = describe(p, w);
                        let mine = rights.can(p);
                        rsx! {
                            label { key: "{p as i64}", class: "toggle", title: if !mine { {ts!("Bu izin sende olmadığı için değiştiremezsin", "You can't change this because you don't have it")} },
                                input { r#type: "checkbox", checked: permissions().has(p), disabled: !mine,
                                    onchange: move |e| { permissions.set(permissions().with(p, e.checked())); saved.set(false) } }
                                div { strong { "{title}" } small { class: "muted", "{detail}" } }
                            }
                        }
                    }
                }
            }
            ErrorBox { message: error() }
            div { class: "row spread",
                if !is_default {
                    button { class: "danger", r#type: "button", disabled: !editable, onclick: delete,
                        if confirm_delete() { {ts!("Emin misin? Rolü sil", "Are you sure? Delete role")} } else { {ts!("Rolü sil", "Delete role")} } }
                }
                div { class: "row",
                    if saved() { span { class: "ok", {ts!("Kaydedildi", "Saved")} } }
                    button { class: "primary", r#type: "submit", disabled: !editable, {ts!("Kaydet", "Save")} }
                }
            }
        }
    }
}

/// Kanal oluşturma ve düzenleme pencerelerindeki izin bölümü.
#[component]
pub fn ChannelAccess(
    server_id: Uuid,
    roles: Vec<Role>,
    kind: ChannelKind,
    is_private: Signal<bool>,
    overrides: Signal<Vec<Override>>,
) -> Element {
    let store = use_store();
    let w = use_words();
    let rights = store.rights(server_id);
    let mut role_id = use_signal(|| server_id);
    let get = move |role: Uuid| {
        overrides.read().iter().find(|o| o.role_id == role).copied().unwrap_or(Override { role_id: role, allow: Permissions::NONE, deny: Permissions::NONE })
    };
    // `Some(true)`: izinli, `Some(false)`: yasak, `None`: rolün kendi iznine bırakılmış.
    let mut set = move |role: Uuid, p: Perm, value: Option<bool>| {
        let o = get(role);
        let o = Override { role_id: role, allow: o.allow.with(p, value == Some(true)), deny: o.deny.with(p, value == Some(false)) };
        let mut list = overrides.write();
        list.retain(|x| x.role_id != role);
        if (o.allow | o.deny) != Permissions::NONE {
            list.push(o);
        }
    };
    let custom: Vec<Role> = roles.iter().filter(|r| !r.is_default()).cloned().collect();
    let role = role_id();
    let perms = Perm::CHANNEL.iter().copied().filter(move |p| match p {
        // Özel kanalda kimin göreceği yukarıdaki listeden seçilir.
        Perm::ViewChannels => !is_private(),
        Perm::PublishAnnouncements => kind == ChannelKind::Announcement,
        _ => true,
    });

    rsx! {
        label { class: "toggle",
            input { r#type: "checkbox", checked: is_private(), onchange: move |e| is_private.set(e.checked()) }
            div {
                strong { {ts!("Özel kanal", "Private channel")} }
                small { class: "muted", {ts!("Sadece seçilen roller ve yöneticiler görür.", "Only the selected roles and administrators can see it.")} }
            }
        }
        if is_private() {
            fieldset { class: "access-roles",
                legend { {ts!("Kimler görebilir?", "Who can see it?")} }
                if custom.is_empty() {
                    p { class: "muted", {t!("Henüz rol yok; şimdilik sadece yöneticiler görür. {0} ayarlarındaki Roller bölümünden ekleyebilirsin.", "No roles yet; only administrators can see it for now. {0} settings have a Roles section to add some.", crate::layouts::cap(w.base))} }
                }
                for r in custom.iter().cloned() {
                    label { key: "{r.id}", class: "toggle",
                        input { r#type: "checkbox", checked: get(r.id).allow.has(Perm::ViewChannels),
                            onchange: move |e| set(r.id, Perm::ViewChannels, e.checked().then_some(true)) }
                        span { class: "role-label", RoleDot { color: r.color.clone() } "{r.name}" }
                    }
                }
            }
        }
        details { class: "channel-permissions",
            summary { {ts!("Role göre ayrıntılı izinler", "Detailed permissions per role")} }
            label { {ts!("Rol", "Role")}
                select { onchange: move |e| if let Ok(id) = e.value().parse() { role_id.set(id) },
                    option { value: "{server_id}", selected: role == server_id, "@herkes" }
                    for r in custom.iter() { option { key: "{r.id}", value: "{r.id}", selected: role == r.id, "{r.name}" } }
                }
            }
            for p in perms {
                {
                    let (title, _) = describe(p, w);
                    let o = get(role);
                    let value = if o.allow.has(p) { Some(true) } else if o.deny.has(p) { Some(false) } else { None };
                    rsx! {
                        div { key: "{role}-{p as i64}", class: "permission-row", role: "radiogroup", aria_label: "{title}",
                            span { "{title}" }
                            for (v, label) in [(Some(false), ts!("Yasak", "Deny")), (None, ts!("Rolden", "Inherit")), (Some(true), ts!("İzinli", "Allow"))] {
                                button { key: "{label}", r#type: "button", role: "radio", aria_checked: value == v, disabled: !rights.can(p),
                                    class: match (value == v, v) { (true, Some(true)) => "allow", (true, Some(false)) => "deny", (true, None) => "active", _ => "" },
                                    onclick: move |_| set(role, p, v), "{label}" }
                            }
                        }
                    }
                }
            }
            p { class: "muted", small { {ts!("\"Rolden\": rolün genel izni geçerli olur.", "\"Inherit\": the role's general permission applies.")} } }
        }
    }
}
