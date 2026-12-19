//! Sunucu ayarları: ad, ikon, davetler, silme ya da ayrılma.

use dioxus::prelude::*;
use shared::{ServerDetail, UpdateServer};
use uuid::Uuid;

use crate::{
    Route, api,
    components::{ErrorBox, Glyph, ServerIcon, copy_to_clipboard, local_time, read_image},
    layouts::{SettingsFrame, SettingsTab, cap, use_words},
    session::use_session,
    store::{Event, use_store},
};

#[component]
pub fn ServerSettingsPage(id: Uuid) -> Element {
    let session = use_session();
    let store = use_store();
    let nav = navigator();
    let w = use_words();
    let mut tab = use_signal(|| 0usize);
    let my_id = session.read().me().map(|m| m.id);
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
        return rsx! { main { class: "page", p { class: "err", "{err}" } Link { to: Route::Home {}, "Ana sayfa" } } };
    }
    let Some(server) = store.details.read().get(&id).cloned() else {
        return rsx! { main { class: "page muted", "Yükleniyor..." } };
    };
    let is_owner = my_id == Some(server.owner_id);

    let tabs = if is_owner {
        vec![
            SettingsTab::new("Genel", "Ad ve ikon", Glyph::Gear),
            SettingsTab::new("Davetler", "Geçerli davet bağlantıları", Glyph::Invite),
            SettingsTab::new(format!("{} sil", cap(w.acc)), "Geri alınamaz", Glyph::Trash),
        ]
    } else {
        vec![SettingsTab::new(format!("{} ayrıl", cap(w.abl)), "Üyeliğini sonlandır", Glyph::Door)]
    };
    rsx! {
        SettingsFrame { title: "{cap(w.base)} ayarları", tabs,
            hero: rsx! {
                ServerIcon { name: server.name.clone(), url: server.icon_url.clone(), size: 56 }
                h2 { "{server.name}" }
            },
            active: if is_owner { tab() } else { 0 },
            on_select: move |i| tab.set(i),
            on_close: move |_| { nav.push(store.last_route.peek().clone().unwrap_or(Route::ServerPage { id })); },
            match (is_owner, tab()) {
                (false, _) => rsx! {
                    p { class: "muted", "{cap(w.base)} ayarlarını sadece {w.base} sahibi değiştirebilir. Roller ve izinler 10. günde eklenecek." }
                    LeaveServer { server: server.clone() }
                },
                (true, 1) => rsx! { InviteList { server_id: id } },
                (true, 2) => rsx! { DeleteServer { server: server.clone() } },
                _ => rsx! { GeneralSettings { server: server.clone() } },
            }
        }
    }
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
    let mut error = use_signal(|| None::<String>);
    let mut saved = use_signal(|| false);
    let id = server.id;

    let save = move |evt: FormEvent| {
        evt.prevent_default();
        spawn(async move {
            match api::update_server(id, &UpdateServer { name: Some(name()), is_public: None }).await {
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
            h3 { "Genel" }
            div { class: "avatar-row",
                ServerIcon { name: server.name.clone(), url: server.icon_url.clone(), size: 80 }
                label { class: "button",
                    "İkon yükle"
                    input { r#type: "file", accept: shared::AVATAR_TYPES.join(","), class: "hidden", onchange: upload }
                }
                if server.icon_url.is_some() {
                    button { r#type: "button", onclick: remove_icon, "Kaldır" }
                }
            }
            label { "{cap(w.base)} adı"
                input { value: "{name}", maxlength: 100, oninput: move |e| { name.set(e.value()); saved.set(false) } }
            }
            p { class: "muted", "{server.member_count} üye · Oluşturma: {local_time(server.created_at, \"%d.%m.%Y\")}" }
            ErrorBox { message: error() }
            div { class: "row",
                button { class: "primary", r#type: "submit", "Kaydet" }
                if saved() { span { class: "ok", "Kaydedildi" } }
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
            h3 { "Geçerli davetler" }
            match &*invites.read() {
                None => rsx! { p { class: "muted", "Yükleniyor..." } },
                Some(Err(e)) => rsx! { ErrorBox { message: Some(e.message.clone()) } },
                Some(Ok(list)) if list.is_empty() => rsx! {
                    p { class: "muted", "Geçerli davet yok. {cap(w.base)} menüsündeki \"Davet et\" ile oluşturabilirsin." }
                },
                Some(Ok(list)) => rsx! {
                    table { class: "table",
                        thead { tr { th { "Kod" } th { "Kullanım" } th { "Bitiş" } th {} } }
                        tbody {
                            for inv in list.iter().cloned() {
                                tr { key: "{inv.code}",
                                    td { code { "{inv.code}" } }
                                    td { "{inv.uses}"
                                        if let Some(max) = inv.max_uses { " / {max}" } }
                                    td { match inv.expires_at {
                                        Some(t) => local_time(t, "%d.%m.%Y %H:%M"),
                                        None => "Süresiz".into(),
                                    } }
                                    td { class: "row",
                                        button { onclick: { let c = inv.code.clone(); move |_| copy_to_clipboard(&api::invite_link(&c)) }, "Kopyala" }
                                        button { class: "danger",
                                            onclick: { let c = inv.code.clone(); move |_| {
                                                let c = c.clone();
                                                spawn(async move { if api::delete_invite(&c).await.is_ok() { invites.restart() } });
                                            } },
                                            "Sil"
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
            h3 { "{cap(w.acc)} sil" }
            p { class: "muted", "Tüm kanallar, mesajlar ve davetler kalıcı olarak silinir. Bu işlem geri alınamaz." }
            label { "Onaylamak için {w.gen_} adını yaz: " strong { "{server.name}" }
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
                    "{cap(w.acc)} kalıcı olarak sil"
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
            h3 { "{cap(w.abl)} ayrıl" }
            p { class: "muted", "Tekrar katılmak için yeni bir davet bağlantısı gerekir." }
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
                    if confirm() { "Emin misin? {server.name} {w.own_abl} ayrıl" } else { "{cap(w.abl)} ayrıl" }
                }
            }
        }
    }
}
