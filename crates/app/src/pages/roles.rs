//! Roller: ayarlardaki rol listesi ve düzenleyici, kanal pencerelerindeki izinler.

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
        Perm::Administrator => s("Yönetici", "Bütün izinler ve bütün kanallar. Sadece güvendiğin kişilere ver."),
        Perm::ManageServer => (format!("{} yönet", crate::layouts::cap(w.acc)), "Adı ve ikonu değiştirir, davetleri görür ve siler.".into()),
        Perm::ManageRoles => s("Rolleri yönet", "Kendi rolünün altındaki rolleri düzenler ve üyelere verir."),
        Perm::ManageChannels => s("Kanalları yönet", "Kanal ve kategori oluşturur, düzenler, siler."),
        Perm::KickMembers => s("Üyeleri at", "Atılan kişi yeni bir davetle geri dönebilir."),
        Perm::BanMembers => s("Üyeleri yasakla", "Yasaklanan kişi geri dönemez."),
        Perm::MuteMembers => s("Üyeleri sustur", "Süresiz susturma ve zaman aşımı."),
        Perm::CreateInvite => s("Davet oluştur", "Yeni kişiler davet eder."),
        Perm::ViewChannels => s("Kanalları gör", "Kanalları ve mesajları okur."),
        Perm::SendMessages => s("Mesaj gönder", "Metin kanallarına yazar."),
        Perm::AttachFiles => s("Dosya ekle", "Resim ve dosya gönderir."),
        Perm::AddReactions => s("Tepki ver", "Mesajlara emoji ile tepki verir."),
        Perm::MentionEveryone => s("@herkes ve rolleri an", "Herkese ya da bir roldeki herkese haber verir."),
        Perm::ManageMessages => s("Mesajları yönet", "Başkalarının mesajlarını siler."),
        Perm::PublishAnnouncements => s("Duyuru yayınla", "Duyuru kanallarına yazar."),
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
        let name = std::iter::once("Yeni rol".to_string())
            .chain((2..).map(|i| format!("Yeni rol {i}")))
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
                h3 { "Roller" }
                button { class: "primary", disabled: busy(), onclick: create, Icon { glyph: Glyph::Plus, size: 16 } "Rol oluştur" }
            }
            p { class: "muted", "Üstteki rol, alttakileri yönetebilir. Adın rengi, rengi olan en üstteki rolden gelir." }
            ErrorBox { message: error() }
            div { class: "role-list",
                for (i, r) in custom.iter().cloned().enumerate() {
                    div { key: "{r.id}", class: "role-row",
                        button { class: "role-main", title: "Rolü düzenle", onclick: move |_| selected.set(Some(r.id)),
                            RoleDot { color: r.color.clone() }
                            span { class: "member-name", "{r.name}" }
                            small { class: "muted", "{count(r.id)} üye" }
                            if r.position >= top { span { class: "muted", title: "Bu rolü düzenleyemezsin", Icon { glyph: Glyph::Lock, size: 14 } } }
                        }
                        button { class: "icon-button move-up", title: "Yukarı taşı", disabled: busy() || i == 0 || custom[i.max(1) - 1].position >= top || r.position >= top,
                            onclick: { let order = order.clone(); move |_| swap(&order, i, i - 1) }, Icon { glyph: Glyph::Chevron, size: 16 } }
                        button { class: "icon-button", title: "Aşağı taşı", disabled: busy() || i + 1 == custom.len() || r.position >= top,
                            onclick: { let order = order.clone(); move |_| swap(&order, i, i + 1) }, Icon { glyph: Glyph::Chevron, size: 16 } }
                    }
                }
                div { class: "role-row",
                    button { class: "role-main", title: "Rolü düzenle", onclick: move |_| selected.set(Some(server_id)),
                        RoleDot { color: None }
                        span { class: "member-name", "@herkes" }
                        small { class: "muted", "Bütün üyeler ({total})" }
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
                button { class: "icon-button", r#type: "button", title: "Rollere dön", onclick: move |_| on_close.call(()), Icon { glyph: Glyph::Back } }
                RoleDot { color: color() }
                h3 { if is_default { "@herkes" } else { "{name}" } }
            }
            if !editable { p { class: "hint", "Bu rol seninkiyle aynı sırada ya da üstünde olduğu için değiştiremezsin." } }
            if is_default {
                p { class: "muted", "Bütün üyelerde olan rol. Diğer roller buna izin ekler." }
            } else {
                label { "Rol adı"
                    input { value: "{name}", maxlength: 50, disabled: !editable, oninput: move |e| { name.set(e.value()); saved.set(false) } }
                }
                fieldset { class: "color-picker", disabled: !editable,
                    legend { "Renk" }
                    button { r#type: "button", class: if color().is_none() { "swatch none active" } else { "swatch none" }, title: "Renk yok",
                        onclick: move |_| { color.set(None); saved.set(false) } }
                    for c in COLORS.iter().copied() {
                        button { key: "{c}", r#type: "button", class: if color().as_deref() == Some(c) { "swatch active" } else { "swatch" },
                            style: "--role: {c};", title: "{c}", onclick: move |_| { color.set(Some(c.to_string())); saved.set(false) } }
                    }
                    input { r#type: "color", title: "Başka renk", value: color().unwrap_or_else(|| "#8b95a5".into()),
                        oninput: move |e| { color.set(Some(e.value())); saved.set(false) } }
                }
            }
            fieldset { class: "permission-list", disabled: !editable,
                legend { "İzinler" }
                for p in Perm::ALL.iter().copied() {
                    {
                        let (title, detail) = describe(p, w);
                        let mine = rights.can(p);
                        rsx! {
                            label { key: "{p as i64}", class: "toggle", title: if !mine { "Bu izin sende olmadığı için değiştiremezsin" },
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
                        if confirm_delete() { "Emin misin? Rolü sil" } else { "Rolü sil" } }
                }
                div { class: "row",
                    if saved() { span { class: "ok", "Kaydedildi" } }
                    button { class: "primary", r#type: "submit", disabled: !editable, "Kaydet" }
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
                strong { "Özel kanal" }
                small { class: "muted", "Sadece seçilen roller ve yöneticiler görür." }
            }
        }
        if is_private() {
            fieldset { class: "access-roles",
                legend { "Kimler görebilir?" }
                if custom.is_empty() {
                    p { class: "muted", "Henüz rol yok; şimdilik sadece yöneticiler görür. {crate::layouts::cap(w.base)} ayarlarındaki Roller bölümünden ekleyebilirsin." }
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
            summary { "Role göre ayrıntılı izinler" }
            label { "Rol"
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
                            for (v, label) in [(Some(false), "Yasak"), (None, "Rolden"), (Some(true), "İzinli")] {
                                button { key: "{label}", r#type: "button", role: "radio", aria_checked: value == v, disabled: !rights.can(p),
                                    class: match (value == v, v) { (true, Some(true)) => "allow", (true, Some(false)) => "deny", (true, None) => "active", _ => "" },
                                    onclick: move |_| set(role, p, v), "{label}" }
                            }
                        }
                    }
                }
            }
            p { class: "muted", small { "\"Rolden\": rolün genel izni geçerli olur." } }
        }
    }
}
