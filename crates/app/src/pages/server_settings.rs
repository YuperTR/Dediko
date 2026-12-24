//! Sunucu ayarları: ad, ikon, roller, üyeler, yasaklılar, davetler, silme ya da ayrılma.

use shared::t;
use shared::ts;
use dioxus::prelude::*;
use shared::{Perm, ServerDetail, UpdateServer};
use uuid::Uuid;

use super::{audit::{AuditLog, AutomodSettings}, moderation::{BanSettings, MemberSettings}, roles::RoleSettings};
use crate::{
    Route, api,
    components::{ErrorBox, Glyph, ServerIcon, copy_to_clipboard, local_time, read_image},
    layouts::{SettingsFrame, SettingsTab, cap, use_words},
    store::{Event, use_store},
};

#[component]
pub fn ServerSettingsPage(id: Uuid) -> Element {
    let store = use_store();
    let nav = navigator();
    let w = use_words();
    let mut section = use_signal(|| None::<Section>);
    use_effect(use_reactive!(|id| {
        if !store.details.read().contains_key(&id) {
            store.ensure_server(id);
        }
    }));
    // Sunucu silindiyse ya da ayrıldıysak ana sayfaya dön.
    use_effect(use_reactive!(|id| {
        if *store.servers_loaded.read() && !store.servers.read().iter().any(|s| s.id == id) {
            nav.replace(Route::Home {});
        }
    }));

    if let Some(err) = store.errors.read().get(&id) {
        return rsx! { main { class: "page", p { class: "err", "{err}" } Link { to: Route::Home {}, {ts!("Ana sayfa", "Home")} } } };
    }
    let Some(server) = store.details.read().get(&id).cloned() else {
        return rsx! { main { class: "page muted", {ts!("Yükleniyor...", "Loading...")} } };
    };
    let rights = store.rights(id);

    // Herkes sadece yetkisi olan bölümleri görür; sonuncusu sil ya da ayrıl.
    let mut sections = vec![];
    if rights.can(Perm::ManageServer) {
        sections.push((Section::General, SettingsTab::new(ts!("Genel", "General"), ts!("Ad ve ikon", "Name and icon"), Glyph::Gear)));
    }
    if rights.can(Perm::ManageRoles) {
        sections.push((Section::Roles, SettingsTab::new(ts!("Roller", "Roles"), ts!("Renkler ve izinler", "Colors and permissions"), Glyph::Shield)));
    }
    if rights.manages_members() {
        sections.push((Section::Members, SettingsTab::new(ts!("Üyeler", "Members"), ts!("Rol verme, susturma, atma", "Roles, mutes, kicks"), Glyph::People)));
    }
    if rights.can(Perm::BanMembers) {
        sections.push((Section::Bans, SettingsTab::new(ts!("Yasaklılar", "Bans"), ts!("Geri dönemeyen kişiler", "People who can't return"), Glyph::Ban)));
    }
    if rights.can(Perm::ManageServer) {
        sections.push((Section::Automod, SettingsTab::new(ts!("Otomatik moderasyon", "Auto moderation"), ts!("Yasaklı kelime ve spam", "Blocked words and spam"), Glyph::Ban)));
        sections.push((Section::Audit, SettingsTab::new(ts!("Denetim kaydı", "Audit log"), ts!("Kim ne yaptı", "Who did what"), Glyph::File)));
        sections.push((Section::Invites, SettingsTab::new(ts!("Davetler", "Invites"), ts!("Geçerli davet bağlantıları", "Active invite links"), Glyph::Invite)));
    }
    sections.push(if rights.is_owner {
        (Section::Delete, SettingsTab::new(t!("{} sil", "Delete {}", cap(w.acc)), ts!("Geri alınamaz", "Can't be undone"), Glyph::Trash))
    } else {
        (Section::Leave, SettingsTab::new(t!("{} ayrıl", "Leave {}", cap(w.abl)), ts!("Üyeliğini sonlandır", "End your membership"), Glyph::Door))
    });
    // Bölüm, numarasıyla değil kendisiyle tutulur: açıkken yetkim değişirse başka bölüme kaymasın.
    let active = section().and_then(|s| sections.iter().position(|(x, _)| *x == s)).unwrap_or(0);
    let ids: Vec<Section> = sections.iter().map(|(s, _)| *s).collect();
    rsx! {
        SettingsFrame { title: t!("{0} ayarları", "{0} settings", cap(w.base)),
            tabs: sections.into_iter().map(|(_, t)| t).collect::<Vec<_>>(),
            hero: rsx! {
                ServerIcon { name: server.name.clone(), url: server.icon_url.clone(), size: 56 }
                h2 { "{server.name}" }
            },
            active,
            on_select: { let ids = ids.clone(); move |i: usize| section.set(ids.get(i).copied()) },
            on_close: move |_| { nav.push(store.last_route.peek().clone().unwrap_or(Route::ServerPage { id })); },
            match ids[active] {
                Section::General => rsx! { GeneralSettings { server: server.clone() } },
                Section::Roles => rsx! { RoleSettings { server: server.clone() } },
                Section::Members => rsx! { MemberSettings { server_id: id } },
                Section::Bans => rsx! { BanSettings { server_id: id } },
                Section::Automod => rsx! { AutomodSettings { key: "{id}", server_id: id } },
                Section::Audit => rsx! { AuditLog { key: "{id}", server_id: id } },
                Section::Invites => rsx! { InviteList { server_id: id } },
                Section::Delete => rsx! { DeleteServer { server: server.clone() } },
                Section::Leave => rsx! { LeaveServer { server: server.clone() } },
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Section {
    General,
    Roles,
    Members,
    Bans,
    Automod,
    Audit,
    Invites,
    Delete,
    Leave,
}

#[component]
fn GeneralSettings(server: ServerDetail) -> Element {
    let w = use_words();
    let mut store = use_store();
    // Sunucudan dönen güncel hali store'a yaz.
    let mut saved_detail = move |d: ServerDetail| {
        store.apply(Event::ServerUpdated(d.summary()));
        store.details.write().insert(d.id, d);
    };
    let mut name = use_signal(|| server.name.clone());
    let mut description = use_signal(|| server.description.clone());
    let mut public = use_signal(|| server.is_public);
    let mut error = use_signal(|| None::<String>);
    let mut saved = use_signal(|| false);
    let id = server.id;

    let save = move |evt: FormEvent| {
        evt.prevent_default();
        spawn(async move {
            match api::update_server(id, &UpdateServer { name: Some(name()), is_public: Some(public()), description: Some(description()) }).await {
                Ok(d) => {
                    saved.set(true);
                    error.set(None);
                    saved_detail(d);
                }
                Err(e) => error.set(Some(e.message)),
            }
        });
    };
    let upload = move |evt: FormEvent| {
        let files = evt.files();
        spawn(async move {
            let Some(file) = files.into_iter().next() else { return };
            let result = match read_image(file).await {
                Ok((bytes, ct)) => api::upload_server_icon(id, bytes, ct).await.map_err(|e| e.message),
                Err(e) => Err(e),
            };
            match result {
                Ok(d) => {
                    error.set(None);
                    saved_detail(d);
                }
                Err(e) => error.set(Some(e)),
            }
        });
    };
    let remove_icon = move |_| {
        spawn(async move {
            if let Ok(d) = api::delete_server_icon(id).await {
                saved_detail(d);
            }
        });
    };

    rsx! {
        form { class: "card", onsubmit: save,
            h3 { {ts!("Genel", "General")} }
            div { class: "avatar-row",
                ServerIcon { name: server.name.clone(), url: server.icon_url.clone(), size: 80 }
                label { class: "button",
                    {ts!("İkon yükle", "Upload icon")}
                    input { r#type: "file", accept: shared::AVATAR_TYPES.join(","), class: "hidden", onchange: upload }
                }
                if server.icon_url.is_some() {
                    button { r#type: "button", onclick: remove_icon, {ts!("Kaldır", "Remove")} }
                }
            }
            label { {t!("{0} adı", "{0} name", cap(w.base))}
                input { value: "{name}", maxlength: 100, oninput: move |e| { name.set(e.value()); saved.set(false) } }
            }
            label { {ts!("Tanıtım", "Description")}
                textarea { value: "{description}", rows: "3", maxlength: shared::SERVER_DESCRIPTION_MAX as i64,
                    placeholder: ts!("Keşfet sayfasında görünür", "Shown on the Discover page"),
                    oninput: move |e| { description.set(e.value()); saved.set(false) } }
            }
            label { class: "toggle",
                input { r#type: "checkbox", checked: public(), onchange: move |e| { public.set(e.checked()); saved.set(false) } }
                div { strong { {ts!("Herkese açık", "Public")} } small { class: "muted", {ts!("Keşfet sayfasında görünür, herkes davetsiz katılabilir.", "Shown on the Discover page; anyone can join without an invite.")} } }
            }
            p { class: "muted", {t!("{0} üye · Oluşturma: {1}", "{0} members · Created: {1}", server.member_count, local_time(server.created_at, "%d.%m.%Y"))} }
            ErrorBox { message: error() }
            div { class: "row",
                button { class: "primary", r#type: "submit", {ts!("Kaydet", "Save")} }
                if saved() { span { class: "ok", {ts!("Kaydedildi", "Saved")} } }
            }
        }
    }
}

#[component]
fn InviteList(server_id: Uuid) -> Element {
    let w = use_words();
    let mut invites = use_resource(use_reactive!(|server_id| async move { api::invites(server_id).await }));
    rsx! {
        section { class: "card",
            h3 { {ts!("Geçerli davetler", "Active invites")} }
            match &*invites.read() {
                None => rsx! { p { class: "muted", {ts!("Yükleniyor...", "Loading...")} } },
                Some(Err(e)) => rsx! { ErrorBox { message: Some(e.message.clone()) } },
                Some(Ok(list)) if list.is_empty() => rsx! {
                    p { class: "muted", {t!("Geçerli davet yok. {0} menüsündeki \"Davet et\" ile oluşturabilirsin.", "No active invites. Create one with \"Invite people\" in the {0} menu.", cap(w.base))} }
                },
                Some(Ok(list)) => rsx! {
                    table { class: "table",
                        thead { tr { th { {ts!("Kod", "Code")} } th { {ts!("Kullanım", "Uses")} } th { {ts!("Bitiş", "To date")} } th {} } }
                        tbody {
                            for inv in list.iter().cloned() {
                                tr { key: "{inv.code}",
                                    td { code { "{inv.code}" } }
                                    td { "{inv.uses}"
                                        if let Some(max) = inv.max_uses { " / {max}" } }
                                    td { match inv.expires_at {
                                        Some(t) => local_time(t, "%d.%m.%Y %H:%M"),
                                        None => ts!("Süresiz", "No time limit").into(),
                                    } }
                                    td { class: "row",
                                        button { onclick: { let c = inv.code.clone(); move |_| copy_to_clipboard(&api::invite_link(&c)) }, {ts!("Kopyala", "Copy")} }
                                        button { class: "danger",
                                            onclick: { let c = inv.code.clone(); move |_| {
                                                let c = c.clone();
                                                spawn(async move { if api::delete_invite(&c).await.is_ok() { invites.restart() } });
                                            } },
                                            {ts!("Sil", "Delete")}
                                        }
                                    }
                                }
                            }
                        }
                    }
                },
            }
        }
    }
}

#[component]
fn DeleteServer(server: ServerDetail) -> Element {
    let w = use_words();
    let store = use_store();
    let nav = navigator();
    let mut confirm = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let matches = confirm() == server.name;
    let id = server.id;

    rsx! {
        section { class: "card danger-zone",
            h3 { {cap(&t!("{0} sil", "delete {0}", w.acc))} }
            p { class: "muted", {ts!("Tüm kanallar, mesajlar ve davetler kalıcı olarak silinir. Bu işlem geri alınamaz.", "All channels, messages and invites are permanently deleted. This can't be undone.")} }
            label { {t!("Onaylamak için {0} adını yaz: ", "Type the {0} name to confirm: ", w.gen_)} strong { "{server.name}" }
                input { value: "{confirm}", oninput: move |e| confirm.set(e.value()) }
            }
            ErrorBox { message: error() }
            div { class: "row",
                button { class: "danger", disabled: !matches,
                    onclick: move |_| {
                        spawn(async move {
                            match api::delete_server(id).await {
                                Ok(()) => {
                                    store.apply(Event::ServerRemoved { server_id: id });
                                    nav.replace(Route::Home {});
                                }
                                Err(e) => error.set(Some(e.message)),
                            }
                        });
                    },
                    {cap(&t!("{0} kalıcı olarak sil", "permanently delete {0}", w.acc))}
                }
            }
        }
    }
}

#[component]
fn LeaveServer(server: ServerDetail) -> Element {
    let w = use_words();
    let store = use_store();
    let nav = navigator();
    let mut confirm = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let id = server.id;

    rsx! {
        section { class: "card danger-zone",
            h3 { {cap(&t!("{0} ayrıl", "leave {0}", w.abl))} }
            p { class: "muted", {ts!("Tekrar katılmak için yeni bir davet bağlantısı gerekir.", "You'll need a new invite link to join again.")} }
            ErrorBox { message: error() }
            div { class: "row",
                button { class: "danger",
                    onclick: move |_| {
                        if !confirm() { confirm.set(true); return; }
                        spawn(async move {
                            match api::leave_server(id).await {
                                Ok(()) => {
                                    store.apply(Event::ServerRemoved { server_id: id });
                                    nav.replace(Route::Home {});
                                }
                                Err(e) => error.set(Some(e.message)),
                            }
                        });
                    },
                    if confirm() { {t!("Emin misin? {0} {1} ayrıl", "Are you sure? Leave the {0} {1}", server.name, w.own_abl)} } else { {cap(&t!("{0} ayrıl", "leave {0}", w.abl))} }
                }
            }
        }
    }
}
