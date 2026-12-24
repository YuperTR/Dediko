//! Yönetici paneli: istatistikler, kullanıcılar (askıya alma) ve sunucular (silme).
//! Sadece sunucudaki `ADMIN_USERS` listesindekiler görür; başkası "Sayfa bulunamadı" alır.

use dioxus::prelude::*;
use shared::{AdminServer, AdminStats, AdminUser, t, ts};

use crate::{
    Route, api,
    components::{Avatar, ErrorBox, Glyph, Icon, Modal, ServerIcon, local_time},
    pages::message_parts::file_size,
    session::use_session,
};

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Stats,
    Users,
    Servers,
}

#[component]
pub fn AdminPage() -> Element {
    let nav = navigator();
    let session = use_session();
    let mut tab = use_signal(|| Tab::Stats);
    let admin = session.read().me().is_some_and(|m| m.is_admin);
    if !admin {
        return rsx! {
            main { class: "admin-page",
                h1 { {ts!("Sayfa bulunamadı", "Page not found")} }
                Link { class: "button", to: Route::Home {}, {ts!("Ana sayfaya dön", "Back to home")} }
            }
        };
    }
    let tabs = [(Tab::Stats, ts!("İstatistikler", "Statistics")), (Tab::Users, ts!("Kullanıcılar", "Users")), (Tab::Servers, ts!("Sunucular", "Servers"))];
    rsx! {
        main { class: "admin-page",
            header { class: "discover-head",
                button { class: "icon-button", title: ts!("Geri", "Back"), aria_label: ts!("Geri", "Back"),
                    onclick: move |_| { if nav.can_go_back() { nav.go_back() } else { nav.push(Route::Home {}); } },
                    Icon { glyph: Glyph::Back } }
                div {
                    h1 { Icon { glyph: Glyph::Shield, size: 26 } {ts!("Yönetici paneli", "Admin panel")} }
                    p { class: "muted", {ts!("Bütün Dediko: kullanım, hesaplar ve sunucular", "All of Dediko: usage, accounts and servers")} }
                }
            }
            div { class: "segmented admin-tabs", role: "tablist",
                for (t, label) in tabs {
                    button { key: "{label}", role: "tab", aria_selected: tab() == t, class: if tab() == t { "active" }, onclick: move |_| tab.set(t), "{label}" }
                }
            }
            match tab() {
                Tab::Stats => rsx! { Stats {} },
                Tab::Users => rsx! { Users {} },
                Tab::Servers => rsx! { Servers {} },
            }
        }
    }
}

#[component]
fn Stats() -> Element {
    let mut stats = use_resource(|| async { api::admin_stats().await });
    let content = match &*stats.read() {
        None => rsx! { p { class: "muted", {ts!("Yükleniyor...", "Loading...")} } },
        Some(Err(e)) => rsx! { ErrorBox { message: Some(e.message.clone()) } },
        Some(Ok(s)) => rsx! { StatsView { stats: s.clone() } },
    };
    rsx! {
        div { class: "admin-toolbar", button { onclick: move |_| stats.restart(), {ts!("Yenile", "Refresh")} } }
        {content}
    }
}

#[component]
fn StatsView(stats: AdminStats) -> Element {
    let s = &stats;
    let tiles = [
        (ts!("Kullanıcı", "Users"), s.users.to_string(), t!("{0} şu an çevrimiçi", "{0} online now", s.online)),
        (ts!("Yeni kullanıcı", "New users"), s.new_users_week.to_string(), ts!("son 7 gün", "last 7 days").to_string()),
        (ts!("Sunucu", "Servers"), s.servers.to_string(), t!("{0} herkese açık", "{0} public", s.public_servers)),
        (ts!("Mesaj", "Messages"), s.messages.to_string(), t!("bugün {0}", "{0} today", s.messages_today)),
        (ts!("Özel sohbet", "Direct chats"), s.conversations.to_string(), ts!("birebir ve grup", "one-to-one and group").to_string()),
        (ts!("Dosya", "Files"), s.attachments.to_string(), file_size(s.attachment_bytes)),
        (ts!("Askıda", "Suspended"), s.suspended.to_string(), ts!("hesap", "accounts").to_string()),
    ];
    let max = s.daily.iter().map(|d| d.messages).max().unwrap_or(0).max(1);
    rsx! {
        ul { class: "admin-tiles",
            for (label, value, note) in tiles {
                li { key: "{label}", small { class: "muted", "{label}" } strong { "{value}" } small { class: "muted", "{note}" } }
            }
        }
        section { class: "card admin-chart",
            h3 { {t!("Son {0} günde mesajlar", "Messages in the last {0} days", s.daily.len())} }
            div { class: "admin-bars", role: "img",
                aria_label: s.daily.iter().map(|d| format!("{}: {}", d.day.format("%d.%m"), d.messages)).collect::<Vec<_>>().join(", "),
                for d in s.daily.iter() {
                    div { key: "{d.day}", class: "admin-bar", title: t!("{0}: {1} mesaj, {2} yeni kullanıcı", "{0}: {1} messages, {2} new users", d.day.format("%d.%m.%Y"), d.messages, d.users),
                        span { class: "admin-bar-value", "{d.messages}" }
                        div { class: "admin-bar-fill", style: "height: {d.messages * 100 / max}%;" }
                        small { class: "muted", {d.day.format("%d.%m").to_string()} }
                    }
                }
            }
        }
    }
}

#[component]
fn Users() -> Element {
    let session = use_session();
    let me = session.read().me().map(|m| m.id);
    let mut q = use_signal(String::new);
    let mut list = use_resource(move || async move { api::admin_users(&q()).await });
    let mut confirm = use_signal(|| None::<AdminUser>);
    let mut reset = use_signal(|| None::<AdminUser>);
    // Sıfırlanan şifre: kimin ve ne; pencere kapanınca unutulur.
    let mut temp = use_signal(|| None::<(String, String)>);
    let mut error = use_signal(|| None::<String>);
    let do_reset = move |u: AdminUser| {
        spawn(async move {
            match api::admin_reset_password(u.id).await {
                Ok(t) => { error.set(None); temp.set(Some((u.name().to_string(), t.password))) }
                Err(e) => error.set(Some(e.message)),
            }
        });
    };
    let toggle = move |u: AdminUser, suspend: bool| {
        spawn(async move {
            match api::admin_suspend(u.id, suspend).await {
                Ok(()) => { error.set(None); list.restart() }
                Err(e) => error.set(Some(e.message)),
            }
        });
    };
    let rows = match &*list.read() {
        None => rsx! { p { class: "muted", {ts!("Yükleniyor...", "Loading...")} } },
        Some(Err(e)) => rsx! { ErrorBox { message: Some(e.message.clone()) } },
        Some(Ok(l)) if l.is_empty() => rsx! { p { class: "muted", {ts!("Kimse bulunamadı.", "No one found.")} } },
        Some(Ok(l)) => rsx! {
            div { class: "table-scroll",
                table { class: "table admin-table",
                    thead { tr { th { {ts!("Kullanıcı", "User")} } th { {ts!("E-posta", "Email")} } th { {ts!("Katılma", "Joined")} } th { {ts!("Sunucu", "Servers")} } th { {ts!("Mesaj", "Messages")} } th {} } }
                    tbody {
                        for u in l.iter().cloned() {
                            tr { key: "{u.id}", class: if u.suspended { "suspended" },
                                td { div { class: "admin-person",
                                    Avatar { name: u.name().to_string(), url: u.avatar_url.clone(), size: 30 }
                                    div { strong { "{u.name()}" } small { class: "muted", "@{u.username}" } }
                                    if u.is_admin { span { class: "pill", {ts!("Yönetici", "Admin")} } }
                                    if u.suspended { span { class: "pill danger", {ts!("Askıda", "Suspended")} } }
                                    else if u.online { span { class: "pill ok", {ts!("Çevrimiçi", "Online")} } }
                                } }
                                td { class: "muted", "{u.email}" }
                                td { {local_time(u.created_at, "%d.%m.%Y")} }
                                td { "{u.servers}" }
                                td { "{u.messages}" }
                                td { class: "admin-actions",
                                    if !u.is_admin && Some(u.id) != me {
                                        button { onclick: { let u = u.clone(); move |_| reset.set(Some(u.clone())) }, {ts!("Şifreyi sıfırla", "Reset password")} }
                                    }
                                    if u.suspended {
                                        button { onclick: { let u = u.clone(); move |_| toggle(u.clone(), false) }, {ts!("Askıyı kaldır", "Unsuspend")} }
                                    } else if !u.is_admin && Some(u.id) != me {
                                        button { class: "danger", onclick: { let u = u.clone(); move |_| confirm.set(Some(u.clone())) }, {ts!("Askıya al", "Suspend")} }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        },
    };
    rsx! {
        div { class: "admin-toolbar",
            input { r#type: "search", value: "{q}", placeholder: ts!("Ad, kullanıcı adı ya da e-posta", "Name, username or email"), aria_label: ts!("Kullanıcı ara", "Search users"),
                oninput: move |e| q.set(e.value()) }
        }
        ErrorBox { message: error() }
        {rows}
        if let Some(u) = reset() {
            Modal { title: t!("{0} için yeni şifre verilsin mi?", "Give {0} a new password?", u.name()), on_close: move |_| reset.set(None),
                p { {ts!("Şifresini unutan kişiye geçici bir şifre verilir. Şimdiki şifresi geçersiz olur ve bütün cihazlarından çıkış yapılır. Yeni şifreyi ona sen iletirsin; o da girdikten sonra Ayarlar > Hesap'tan değiştirir.", "Someone who forgot their password gets a temporary one. Their current password stops working and they're signed out everywhere. You pass the new password on; they change it in Settings > Account after signing in.")} }
                div { class: "row modal-actions",
                    button { onclick: move |_| reset.set(None), {ts!("Vazgeç", "Cancel")} }
                    button { class: "danger", onclick: { let u = u.clone(); move |_| { reset.set(None); do_reset(u.clone()) } }, {ts!("Şifreyi sıfırla", "Reset password")} }
                }
            }
        }
        if let Some((name, password)) = temp() {
            Modal { title: t!("{name} için geçici şifre", "Temporary password for {name}"), on_close: move |_| temp.set(None),
                p { {ts!("Bu şifre bir kez gösterilir. Kişiye ilet:", "This password is shown only once. Pass it on:")} }
                p { code { class: "temp-password", "{password}" } }
                div { class: "row modal-actions",
                    button { class: "primary", onclick: move |_| temp.set(None), {ts!("Tamam", "Done")} }
                }
            }
        }
        if let Some(u) = confirm() {
            Modal { title: t!("{0} askıya alınsın mı?", "Suspend {0}?", u.name()), on_close: move |_| confirm.set(None),
                p { {ts!("Hesaptan hemen çıkış yapılır ve tekrar giriş yapılamaz. Mesajları ve sunucuları silinmez; askıyı sonra kaldırabilirsin.", "They're signed out right away and can't sign in again. Their messages and servers stay; you can unsuspend later.")} }
                div { class: "row modal-actions",
                    button { onclick: move |_| confirm.set(None), {ts!("Vazgeç", "Cancel")} }
                    button { class: "danger", onclick: { let u = u.clone(); move |_| { confirm.set(None); toggle(u.clone(), true) } }, {ts!("Askıya al", "Suspend")} }
                }
            }
        }
    }
}

#[component]
fn Servers() -> Element {
    let mut q = use_signal(String::new);
    let mut list = use_resource(move || async move { api::admin_servers(&q()).await });
    let mut confirm = use_signal(|| None::<AdminServer>);
    let mut error = use_signal(|| None::<String>);
    let rows = match &*list.read() {
        None => rsx! { p { class: "muted", {ts!("Yükleniyor...", "Loading...")} } },
        Some(Err(e)) => rsx! { ErrorBox { message: Some(e.message.clone()) } },
        Some(Ok(l)) if l.is_empty() => rsx! { p { class: "muted", {ts!("Sunucu bulunamadı.", "No servers found.")} } },
        Some(Ok(l)) => rsx! {
            div { class: "table-scroll",
                table { class: "table admin-table",
                    thead { tr { th { {ts!("Sunucu", "Server")} } th { {ts!("Sahibi", "Owner")} } th { {ts!("Üye", "Members")} } th { {ts!("Mesaj", "Messages")} } th { {ts!("Oluşturma", "Created")} } th {} } }
                    tbody {
                        for s in l.iter().cloned() {
                            tr { key: "{s.server.id}",
                                td { div { class: "admin-person",
                                    ServerIcon { name: s.server.name.clone(), url: s.server.icon_url.clone(), size: 30 }
                                    strong { "{s.server.name}" }
                                    if s.is_public { span { class: "pill", {ts!("Herkese açık", "Public")} } }
                                } }
                                td { "@{s.owner}" }
                                td { "{s.members}" }
                                td { "{s.messages}" }
                                td { {local_time(s.created_at, "%d.%m.%Y")} }
                                td { button { class: "danger", onclick: { let s = s.clone(); move |_| confirm.set(Some(s.clone())) }, {ts!("Sil", "Delete")} } }
                            }
                        }
                    }
                }
            }
        },
    };
    rsx! {
        div { class: "admin-toolbar",
            input { r#type: "search", value: "{q}", placeholder: ts!("Sunucu ya da sahibinin adı", "Server or owner name"), aria_label: ts!("Sunucu ara", "Search servers"),
                oninput: move |e| q.set(e.value()) }
        }
        ErrorBox { message: error() }
        {rows}
        if let Some(s) = confirm() {
            Modal { title: t!("{0} silinsin mi?", "Delete {0}?", s.server.name), on_close: move |_| confirm.set(None),
                p { {t!("Bütün kanalları ve {0} mesajı kalıcı olarak silinir, {1} üye sunucudan çıkar. Geri alınamaz.", "All its channels and {0} messages are deleted for good, and its {1} members are removed. This can't be undone.", s.messages, s.members)} }
                div { class: "row modal-actions",
                    button { onclick: move |_| confirm.set(None), {ts!("Vazgeç", "Cancel")} }
                    button { class: "danger", onclick: move |_| {
                        let id = s.server.id;
                        confirm.set(None);
                        spawn(async move {
                            match api::admin_delete_server(id).await {
                                Ok(()) => { error.set(None); list.restart() }
                                Err(e) => error.set(Some(e.message)),
                            }
                        });
                    }, {ts!("Kalıcı olarak sil", "Delete for good")} }
                }
            }
        }
    }
}
