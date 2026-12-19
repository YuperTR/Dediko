//! Sunucu görünümü: kanal listesi, seçili kanal ve üye listesi.
//! 6-8. günlerde her düzen bunu kendi tarzında çizecek; veri yükleme ve
//! modallardaki mantık aynen kullanılacak.

use dioxus::prelude::*;
use shared::{
    Category, Channel, ChannelKind, CreateCategory, CreateChannel, CreateInvite, Member,
    ServerDetail, UpdateCategory, UpdateChannel,
};

use uuid::Uuid;

use crate::{
    Route, api,
    components::{Avatar, ErrorBox, Modal, copy_to_clipboard},
    pages::{chat::ChannelChat, social::ProfileModal},
    session::use_session,
    store::{Event, use_store},
};

#[component]
pub fn ServerPage(id: Uuid) -> Element {
    rsx! { ServerPane { id, channel: None } }
}

/// Açık olan pencere.
#[derive(Clone, PartialEq)]
enum Dialog {
    CreateChannel(Option<Uuid>),
    CreateCategory,
    EditChannel(Channel),
    EditCategory(Category),
    Invite,
}

pub fn channel_icon(kind: ChannelKind) -> &'static str {
    match kind {
        ChannelKind::Text => "#",
        ChannelKind::Announcement => "📢",
        ChannelKind::Voice => "🔊",
    }
}

#[component]
pub fn ServerPane(id: Uuid, channel: Option<Uuid>) -> Element {
    let session = use_session();
    let store = use_store();
    let my_id = session.read().me().map(|m| m.id);
    let mut dialog = use_signal(|| None::<Dialog>);
    let nav = navigator();

    // Önbellekte yoksa yükle (ilk açılış, bağlantı yeniden kurulunca, sunucu değişince).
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
    // Kanal seçilmemişse ya da seçili kanal silindiyse ilk metin kanalına geç.
    use_effect(use_reactive!(|id, channel| {
        if let Some(d) = store.details.read().get(&id) {
            let valid = channel.is_some_and(|c| d.channels.iter().any(|x| x.id == c));
            if !valid {
                if let Some(first) = d.channels.iter().find(|c| c.kind != ChannelKind::Voice) {
                    nav.replace(Route::ChannelPage { id, channel: first.id });
                }
            }
        }
    }));

    if let Some(err) = store.errors.read().get(&id) {
        return rsx! {
            div { class: "pane-message",
                p { class: "err", "{err}" }
                Link { to: Route::Home {}, "Ana sayfaya dön" }
            }
        };
    }
    let Some(server) = store.details.read().get(&id).cloned() else {
        return rsx! { div { class: "pane-message muted", "Yükleniyor..." } };
    };
    let members = store.members.read().get(&id).cloned().unwrap_or_default();
    let is_owner = my_id == Some(server.owner_id);
    let active = channel.and_then(|cid| server.channels.iter().find(|c| c.id == cid).cloned());
    let close = move |_| dialog.set(None);

    rsx! {
        div { class: "server-pane",
            ChannelSidebar { server: server.clone(), active: channel, is_owner, dialog }
            section { class: "channel-view",
                match &active {
                    // key: kanal değişince yazma kutusu dahil her şey sıfırlansın.
                    Some(c) => rsx! {
                        div { key: "{c.id}", class: "channel-content",
                            header { class: "channel-header",
                                span { class: "channel-icon", "{channel_icon(c.kind)}" }
                                h2 { "{c.name}" }
                                if let Some(topic) = &c.topic { span { class: "muted topic", "{topic}" } }
                            }
                            ChannelChat { channel: c.clone(),
                                // TODO(10. gün): rol izinleri
                                can_write: c.kind != ChannelKind::Announcement || is_owner }
                        }
                    },
                    None => rsx! { div { class: "pane-message muted", "Bir kanal seç." } },
                }
            }
            MemberList { members }
        }
        match dialog() {
            Some(Dialog::CreateChannel(category)) => rsx! {
                CreateChannelModal { server: server.clone(), category, on_close: close,
                    on_created: move |c: Channel| {
                        dialog.set(None);
                        nav.push(Route::ChannelPage { id: c.server_id, channel: c.id });
                    }
                }
            },
            Some(Dialog::CreateCategory) => rsx! {
                CreateCategoryModal { server_id: server.id, on_close: close, on_done: close }
            },
            Some(Dialog::EditChannel(c)) => rsx! {
                EditChannelModal { channel: c, categories: server.categories.clone(), on_close: close, on_done: close }
            },
            Some(Dialog::EditCategory(c)) => rsx! {
                EditCategoryModal { category: c, on_close: close, on_done: close }
            },
            Some(Dialog::Invite) => rsx! {
                InviteModal { server_id: server.id, server_name: server.name.clone(), on_close: close }
            },
            None => rsx! {},
        }
    }
}

#[component]
fn ChannelSidebar(server: ServerDetail, active: Option<Uuid>, is_owner: bool, dialog: Signal<Option<Dialog>>) -> Element {
    rsx! {
        aside { class: "channel-sidebar",
            header { class: "sidebar-header",
                h2 { title: "{server.name}", "{server.name}" }
                Link { class: "icon-button", to: Route::ServerSettingsPage { id: server.id }, title: "Sunucu ayarları", "⚙" }
            }
            button { class: "invite-button", onclick: move |_| dialog.set(Some(Dialog::Invite)), "Arkadaşlarını davet et" }
            nav { class: "channel-list",
                for c in server.channels_in(None).cloned() {
                    ChannelItem { key: "{c.id}", channel: c, active, is_owner, dialog }
                }
                for cat in server.categories.iter().cloned() {
                    div { key: "{cat.id}", class: "category",
                        div { class: "category-header",
                            span { "{cat.name}" }
                            if is_owner {
                                span { class: "hover-actions",
                                    button { class: "icon-button", title: "Kategoriyi düzenle",
                                        onclick: { let cat = cat.clone(); move |_| dialog.set(Some(Dialog::EditCategory(cat.clone()))) },
                                        "✎" }
                                    button { class: "icon-button", title: "Kanal oluştur",
                                        onclick: move |_| dialog.set(Some(Dialog::CreateChannel(Some(cat.id)))),
                                        "+" }
                                }
                            }
                        }
                        for c in server.channels_in(Some(cat.id)).cloned() {
                            ChannelItem { key: "{c.id}", channel: c, active, is_owner, dialog }
                        }
                    }
                }
            }
            if is_owner {
                div { class: "sidebar-footer",
                    button { onclick: move |_| dialog.set(Some(Dialog::CreateChannel(None))), "+ Kanal" }
                    button { onclick: move |_| dialog.set(Some(Dialog::CreateCategory)), "+ Kategori" }
                }
            }
        }
    }
}

#[component]
fn ChannelItem(channel: Channel, active: Option<Uuid>, is_owner: bool, dialog: Signal<Option<Dialog>>) -> Element {
    let class = if active == Some(channel.id) { "channel-item active" } else { "channel-item" };
    rsx! {
        div { class,
            Link { to: Route::ChannelPage { id: channel.server_id, channel: channel.id },
                span { class: "channel-icon", "{channel_icon(channel.kind)}" }
                span { class: "channel-name", "{channel.name}" }
                if channel.is_private { span { class: "muted", title: "Özel kanal", "🔒" } }
            }
            if is_owner {
                button { class: "icon-button hover-actions", title: "Kanalı düzenle",
                    onclick: { let c = channel.clone(); move |_| dialog.set(Some(Dialog::EditChannel(c.clone()))) },
                    "✎" }
            }
        }
    }
}

#[component]
fn MemberList(members: Vec<Member>) -> Element {
    // Id tutulur ki pencere açıkken profil değişirse güncel hali görünsün.
    let mut profile = use_signal(|| None::<Uuid>);
    let selected = members.iter().find(|m| Some(m.user.id) == profile()).map(|m| m.user.clone());
    rsx! {
        aside { class: "member-list",
            h3 { class: "muted", "Üyeler — {members.len()}" }
            for m in members {
                button { key: "{m.user.id}", class: "member", title: "Profili aç",
                    onclick: move |_| profile.set(Some(m.user.id)),
                    Avatar { name: m.name().to_string(), url: m.user.avatar_url.clone(), size: 32, presence: m.user.presence }
                    div { class: "member-text",
                        span { class: "member-name",
                            "{m.name()}"
                            if m.is_owner { span { class: "owner-badge", title: "Sunucu sahibi", "👑" } }
                        }
                        if let Some(cs) = &m.user.custom_status { small { class: "muted", "{cs}" } }
                    }
                }
            }
        }
        if let Some(user) = selected {
            ProfileModal { user, on_close: move |_| profile.set(None) }
        }
    }
}

/// Kategori seçme kutusu. "" değeri: kategorisiz.
#[component]
fn CategorySelect(categories: Vec<Category>, value: Option<Uuid>, on_change: EventHandler<Option<Uuid>>) -> Element {
    rsx! {
        select {
            onchange: move |e| on_change.call(e.value().parse().ok()),
            option { value: "", selected: value.is_none(), "Kategori yok" }
            for c in categories {
                option { key: "{c.id}", value: "{c.id}", selected: value == Some(c.id), "{c.name}" }
            }
        }
    }
}

#[component]
fn CreateChannelModal(
    server: ServerDetail,
    category: Option<Uuid>,
    on_close: EventHandler<()>,
    on_created: EventHandler<Channel>,
) -> Element {
    let mut name = use_signal(String::new);
    let mut kind = use_signal(|| ChannelKind::Text);
    let mut category = use_signal(|| category);
    let mut topic = use_signal(String::new);
    let mut is_private = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let server_id = server.id;
    let store = use_store();

    // Önizleme: kaydedildiğinde adın nasıl görüneceği.
    let preview = use_memo(move || match kind() {
        ChannelKind::Voice => name().trim().to_string(),
        _ => shared::normalize_channel_name(&name()),
    });

    let submit = move |evt: FormEvent| {
        evt.prevent_default();
        spawn(async move {
            let req = CreateChannel {
                name: name(),
                kind: kind(),
                category_id: category(),
                topic: Some(topic()),
                is_private: is_private(),
            };
            match api::create_channel(server_id, &req).await {
                Ok(c) => {
                    store.apply(Event::ChannelCreated(c.clone()));
                    on_created.call(c)
                }
                Err(e) => error.set(Some(e.message)),
            }
        });
    };

    rsx! {
        Modal { title: "Kanal oluştur", on_close,
            form { class: "stack", onsubmit: submit,
                fieldset { class: "kind-picker",
                    legend { "Kanal türü" }
                    for k in ChannelKind::ALL.iter().copied() {
                        label { class: if kind() == k { "choice active" } else { "choice" },
                            input { r#type: "radio", name: "kind", checked: kind() == k, onchange: move |_| kind.set(k) }
                            span { class: "channel-icon", "{channel_icon(k)}" }
                            strong { "{k.label()}" }
                        }
                    }
                }
                label { "Kanal adı"
                    input { value: "{name}", autofocus: true, maxlength: 100, placeholder: "yeni-kanal",
                        oninput: move |e| name.set(e.value()) }
                    if !preview().is_empty() && preview() != name() {
                        small { class: "muted", "Şöyle kaydedilecek: {channel_icon(kind())} {preview}" }
                    }
                }
                label { "Kategori"
                    CategorySelect { categories: server.categories.clone(), value: category(), on_change: move |v| category.set(v) }
                }
                label { "Konu (isteğe bağlı)"
                    input { value: "{topic}", maxlength: 1024, oninput: move |e| topic.set(e.value()) }
                }
                label { class: "toggle",
                    input { r#type: "checkbox", checked: is_private(), onchange: move |e| is_private.set(e.checked()) }
                    div {
                        strong { "Özel kanal" }
                        small { class: "muted", "Sadece seçilen rollere açık olur (roller 10. günde gelecek)." }
                    }
                }
                ErrorBox { message: error() }
                button { class: "primary", r#type: "submit", disabled: preview().is_empty(), "Oluştur" }
            }
        }
    }
}

#[component]
fn EditChannelModal(channel: Channel, categories: Vec<Category>, on_close: EventHandler<()>, on_done: EventHandler<()>) -> Element {
    let mut name = use_signal(|| channel.name.clone());
    let mut topic = use_signal(|| channel.topic.clone().unwrap_or_default());
    let mut category = use_signal(|| channel.category_id);
    let mut is_private = use_signal(|| channel.is_private);
    let mut error = use_signal(|| None::<String>);
    let mut confirm_delete = use_signal(|| false);
    let id = channel.id;
    let server_id = channel.server_id;
    let store = use_store();

    let submit = move |evt: FormEvent| {
        evt.prevent_default();
        spawn(async move {
            let req = UpdateChannel {
                name: Some(name()),
                topic: Some(topic()),
                category_id: Some(category()),
                is_private: Some(is_private()),
                position: None,
            };
            match api::update_channel(id, &req).await {
                Ok(c) => {
                    store.apply(Event::ChannelUpdated(c));
                    on_done.call(())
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
            match api::delete_channel(id).await {
                Ok(()) => {
                    store.apply(Event::ChannelDeleted { server_id, channel_id: id });
                    on_done.call(())
                }
                Err(e) => error.set(Some(e.message)),
            }
        });
    };

    rsx! {
        Modal { title: "Kanalı düzenle", on_close,
            form { class: "stack", onsubmit: submit,
                label { "Kanal adı"
                    input { value: "{name}", maxlength: 100, oninput: move |e| name.set(e.value()) }
                }
                label { "Konu"
                    input { value: "{topic}", maxlength: 1024, oninput: move |e| topic.set(e.value()) }
                }
                label { "Kategori"
                    CategorySelect { categories, value: category(), on_change: move |v| category.set(v) }
                }
                label { class: "toggle",
                    input { r#type: "checkbox", checked: is_private(), onchange: move |e| is_private.set(e.checked()) }
                    strong { "Özel kanal" }
                }
                ErrorBox { message: error() }
                div { class: "row spread",
                    button { class: "danger", r#type: "button", onclick: delete,
                        if confirm_delete() { "Emin misin? Kanalı sil" } else { "Kanalı sil" }
                    }
                    button { class: "primary", r#type: "submit", "Kaydet" }
                }
            }
        }
    }
}

#[component]
fn CreateCategoryModal(server_id: Uuid, on_close: EventHandler<()>, on_done: EventHandler<()>) -> Element {
    let store = use_store();
    let mut name = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let submit = move |evt: FormEvent| {
        evt.prevent_default();
        spawn(async move {
            match api::create_category(server_id, &CreateCategory { name: name() }).await {
                Ok(c) => {
                    store.apply(Event::CategoryCreated(c));
                    on_done.call(())
                }
                Err(e) => error.set(Some(e.message)),
            }
        });
    };
    rsx! {
        Modal { title: "Kategori oluştur", on_close,
            form { class: "stack", onsubmit: submit,
                label { "Kategori adı"
                    input { value: "{name}", autofocus: true, maxlength: 50, oninput: move |e| name.set(e.value()) }
                }
                ErrorBox { message: error() }
                button { class: "primary", r#type: "submit", "Oluştur" }
            }
        }
    }
}

#[component]
fn EditCategoryModal(category: Category, on_close: EventHandler<()>, on_done: EventHandler<()>) -> Element {
    let mut name = use_signal(|| category.name.clone());
    let mut error = use_signal(|| None::<String>);
    let mut confirm_delete = use_signal(|| false);
    let id = category.id;
    let server_id = category.server_id;
    let store = use_store();

    let submit = move |evt: FormEvent| {
        evt.prevent_default();
        spawn(async move {
            match api::update_category(id, &UpdateCategory { name: Some(name()), position: None }).await {
                Ok(c) => {
                    store.apply(Event::CategoryUpdated(c));
                    on_done.call(())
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
            match api::delete_category(id).await {
                Ok(()) => {
                    store.apply(Event::CategoryDeleted { server_id, category_id: id });
                    on_done.call(())
                }
                Err(e) => error.set(Some(e.message)),
            }
        });
    };

    rsx! {
        Modal { title: "Kategoriyi düzenle", on_close,
            form { class: "stack", onsubmit: submit,
                label { "Kategori adı"
                    input { value: "{name}", maxlength: 50, oninput: move |e| name.set(e.value()) }
                }
                p { class: "muted", "Kategori silinirse içindeki kanallar silinmez, kategorisiz kalır." }
                ErrorBox { message: error() }
                div { class: "row spread",
                    button { class: "danger", r#type: "button", onclick: delete,
                        if confirm_delete() { "Emin misin? Kategoriyi sil" } else { "Kategoriyi sil" }
                    }
                    button { class: "primary", r#type: "submit", "Kaydet" }
                }
            }
        }
    }
}

#[component]
fn InviteModal(server_id: Uuid, server_name: String, on_close: EventHandler<()>) -> Element {
    // Seçenekler: "" = sınırsız / süresiz
    let mut max_uses = use_signal(String::new);
    let mut expires = use_signal(|| "168".to_string());
    let mut link = use_signal(|| None::<String>);
    let mut copied = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);

    let mut generate = move || {
        copied.set(false);
        spawn(async move {
            let req = CreateInvite {
                max_uses: max_uses().parse().ok(),
                expires_in_hours: expires().parse().ok(),
            };
            match api::create_invite(server_id, &req).await {
                Ok(inv) => link.set(Some(api::invite_link(&inv.code))),
                Err(e) => error.set(Some(e.message)),
            }
        });
    };
    // Pencere açılınca varsayılan ayarlarla bir bağlantı üret.
    use_hook(|| generate());

    rsx! {
        Modal { title: "{server_name} sunucusuna davet et", on_close,
            div { class: "stack",
                label { "Davet bağlantısı"
                    div { class: "row",
                        input { value: link().unwrap_or_else(|| "Oluşturuluyor...".into()), readonly: true }
                        button { class: "primary", disabled: link().is_none(),
                            onclick: move |_| if let Some(l) = link() { copy_to_clipboard(&l); copied.set(true) },
                            if copied() { "Kopyalandı" } else { "Kopyala" }
                        }
                    }
                }
                div { class: "row",
                    label { "Geçerlilik süresi"
                        select { onchange: move |e| expires.set(e.value()),
                            for (v, l) in [("1", "1 saat"), ("24", "1 gün"), ("168", "7 gün"), ("720", "30 gün"), ("", "Süresiz")] {
                                option { value: v, selected: expires() == v, "{l}" }
                            }
                        }
                    }
                    label { "Kullanım sınırı"
                        select { onchange: move |e| max_uses.set(e.value()),
                            for (v, l) in [("", "Sınırsız"), ("1", "1 kişi"), ("5", "5 kişi"), ("10", "10 kişi"), ("100", "100 kişi")] {
                                option { value: v, selected: max_uses() == v, "{l}" }
                            }
                        }
                    }
                }
                ErrorBox { message: error() }
                button { onclick: move |_| generate(), "Bu ayarlarla yeni bağlantı oluştur" }
            }
        }
    }
}
