//! Sunucu ayarları: ad, ikon, davetler, silme ya da ayrılma.

use dioxus::prelude::*;
use shared::{ServerDetail, UpdateServer};
use uuid::Uuid;

use crate::{
    Route, api,
    components::{ErrorBox, ServerIcon, copy_to_clipboard, local_time, read_image},
    session::{reload_servers, use_servers, use_session},
};

#[component]
pub fn ServerSettingsPage(id: Uuid) -> Element {
    let session = use_session();
    let my_id = session.read().me().map(|m| m.id);
    let mut detail = use_resource(use_reactive!(|id| async move { api::server(id).await }));

    let server = match &*detail.read() {
        None => return rsx! { main { class: "page muted", "Yükleniyor..." } },
        Some(Err(e)) => return rsx! {
            main { class: "page", p { class: "err", "{e.message}" } Link { to: Route::Home {}, "Ana sayfa" } }
        },
        Some(Ok(d)) => d.clone(),
    };
    let is_owner = my_id == Some(server.owner_id);

    rsx! {
        main { class: "page",
            header { class: "topbar",
                Link { class: "button", to: Route::ServerPage { id }, "← Geri" }
                h1 { "{server.name} · Sunucu ayarları" }
            }
            if is_owner {
                GeneralSettings { server: server.clone(), on_saved: move |_| detail.restart() }
                InviteList { server_id: id }
                DeleteServer { server: server.clone() }
            } else {
                section { class: "card",
                    p { class: "muted", "Sunucu ayarlarını sadece sunucu sahibi değiştirebilir. Roller ve izinler 10. günde eklenecek." }
                }
                LeaveServer { server: server.clone() }
            }
        }
    }
}

#[component]
fn GeneralSettings(server: ServerDetail, on_saved: EventHandler<()>) -> Element {
    let servers = use_servers();
    let mut name = use_signal(|| server.name.clone());
    let mut error = use_signal(|| None::<String>);
    let mut saved = use_signal(|| false);
    let id = server.id;

    let save = move |evt: FormEvent| {
        evt.prevent_default();
        spawn(async move {
            match api::update_server(id, &UpdateServer { name: Some(name()), is_public: None }).await {
                Ok(_) => {
                    saved.set(true);
                    error.set(None);
                    reload_servers(servers).await;
                    on_saved.call(());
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
                Ok(_) => {
                    error.set(None);
                    reload_servers(servers).await;
                    on_saved.call(());
                }
                Err(e) => error.set(Some(e)),
            }
        });
    };
    let remove_icon = move |_| {
        spawn(async move {
            if api::delete_server_icon(id).await.is_ok() {
                reload_servers(servers).await;
                on_saved.call(());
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
            label { "Sunucu adı"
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
    let mut invites = use_resource(use_reactive!(|server_id| async move { api::invites(server_id).await }));
    rsx! {
        section { class: "card",
            h3 { "Geçerli davetler" }
            match &*invites.read() {
                None => rsx! { p { class: "muted", "Yükleniyor..." } },
                Some(Err(e)) => rsx! { ErrorBox { message: Some(e.message.clone()) } },
                Some(Ok(list)) if list.is_empty() => rsx! {
                    p { class: "muted", "Geçerli davet yok. Kanal listesindeki \"Arkadaşlarını davet et\" ile oluşturabilirsin." }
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
    let servers = use_servers();
    let nav = navigator();
    let mut confirm = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let matches = confirm() == server.name;
    let id = server.id;

    rsx! {
        section { class: "card danger-zone",
            h3 { "Sunucuyu sil" }
            p { class: "muted", "Tüm kanallar, mesajlar ve davetler kalıcı olarak silinir. Bu işlem geri alınamaz." }
            label { "Onaylamak için sunucunun adını yaz: " strong { "{server.name}" }
                input { value: "{confirm}", oninput: move |e| confirm.set(e.value()) }
            }
            ErrorBox { message: error() }
            div { class: "row",
                button { class: "danger", disabled: !matches,
                    onclick: move |_| {
                        spawn(async move {
                            match api::delete_server(id).await {
                                Ok(()) => {
                                    reload_servers(servers).await;
                                    nav.replace(Route::Home {});
                                }
                                Err(e) => error.set(Some(e.message)),
                            }
                        });
                    },
                    "Sunucuyu kalıcı olarak sil"
                }
            }
        }
    }
}

#[component]
fn LeaveServer(server: ServerDetail) -> Element {
    let servers = use_servers();
    let nav = navigator();
    let mut confirm = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let id = server.id;

    rsx! {
        section { class: "card danger-zone",
            h3 { "Sunucudan ayrıl" }
            p { class: "muted", "Tekrar katılmak için yeni bir davet bağlantısı gerekir." }
            ErrorBox { message: error() }
            div { class: "row",
                button { class: "danger",
                    onclick: move |_| {
                        if !confirm() { confirm.set(true); return; }
                        spawn(async move {
                            match api::leave_server(id).await {
                                Ok(()) => {
                                    reload_servers(servers).await;
                                    nav.replace(Route::Home {});
                                }
                                Err(e) => error.set(Some(e.message)),
                            }
                        });
                    },
                    if confirm() { "Emin misin? {server.name} sunucusundan ayrıl" } else { "Sunucudan ayrıl" }
                }
            }
        }
    }
}
