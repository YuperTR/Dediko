//! Sunucu sayfası: veri yükleme, yönlendirme ve kanal/kategori/davet pencereleri.
//! Görünümü seçili düzen çizer (`layouts::ServerView`).

use shared::t;
use shared::ts;
use dioxus::prelude::*;
use shared::{
    Category, Channel, ChannelKind, CreateCategory, CreateChannel, CreateInvite, Override, ServerDetail, UpdateCategory, UpdateChannel,
};

use uuid::Uuid;

use super::roles::ChannelAccess;
use crate::{
    Route, api,
    components::{ErrorBox, Glyph, Icon, Modal, copy_to_clipboard},
    layouts::{ServerView, use_ui, use_words},
    store::{Event, use_store},
};

#[component]
pub fn ServerPage(id: Uuid) -> Element {
    rsx! { ServerPane { id, channel: None } }
}

/// Açık olan pencere.
#[derive(Clone, PartialEq)]
pub enum Dialog {
    CreateChannel(Option<Uuid>),
    CreateCategory,
    EditChannel(Channel),
    EditCategory(Category),
    Invite,
    Notifications,
}

pub fn channel_glyph(kind: ChannelKind) -> Glyph {
    match kind {
        ChannelKind::Text => Glyph::Hash,
        ChannelKind::Announcement => Glyph::Megaphone,
        ChannelKind::Voice => Glyph::Speaker,
    }
}

#[component]
pub fn ServerPane(id: Uuid, channel: Option<Uuid>) -> Element {
    let store = use_store();
    let dialog = use_signal(|| None::<Dialog>);
    let nav = navigator();
    // Sunucu düzeni telefonda tek panel gösterir; ilk kanala atlanırsa kanal listesi hiç görünmez.
    let ui = use_ui();
    let open_first = ui.opens_first_channel() && !(ui == crate::layouts::Ui::Server && crate::layouts::narrow_screen());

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
    // Kanal seçilmemişse ya da seçili kanal silindiyse ilk metin kanalına
    // (Sohbet düzeninde kanal listesine) geç.
    use_effect(use_reactive!(|id, channel, open_first| {
        if let Some(d) = store.details.read().get(&id) {
            let valid = channel.is_some_and(|c| d.channels.iter().any(|x| x.id == c));
            if !valid && !open_first {
                if channel.is_some() {
                    nav.replace(Route::ServerPage { id });
                }
            } else if !valid {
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
                Link { to: Route::Home {}, {ts!("Ana sayfaya dön", "Back to home")} }
            }
        };
    }
    let Some(server) = store.details.read().get(&id).cloned() else {
        return rsx! { div { class: "pane-message muted", {ts!("Yükleniyor...", "Loading...")} } };
    };
    let members = store.members.read().get(&id).cloned().unwrap_or_default();
    let rights = store.rights(id);
    let active = channel.and_then(|cid| server.channels.iter().find(|c| c.id == cid).cloned());

    rsx! {
        ServerView { server: server.clone(), members, active, rights, dialog }
        ServerDialogs { server, dialog }
    }
}

/// `dialog`'da açık olan pencere.
#[component]
pub fn ServerDialogs(server: ServerDetail, dialog: Signal<Option<Dialog>>) -> Element {
    let nav = navigator();
    let close = move |_| dialog.set(None);
    rsx! {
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
                EditChannelModal { channel: c, server: server.clone(), on_close: close, on_done: close }
            },
            Some(Dialog::EditCategory(c)) => rsx! {
                EditCategoryModal { category: c, on_close: close, on_done: close }
            },
            Some(Dialog::Invite) => rsx! {
                InviteModal { server_id: server.id, server_name: server.name.clone(), on_close: close }
            },
            Some(Dialog::Notifications) => rsx! {
                super::notifications::NotifyModal { target: server.id, name: server.name.clone(), on_close: close }
            },
            None => rsx! {},
        }
    }
}

/// Kategori seçme kutusu. "" değeri: kategorisiz.
#[component]
fn CategorySelect(categories: Vec<Category>, value: Option<Uuid>, on_change: EventHandler<Option<Uuid>>) -> Element {
    rsx! {
        select {
            onchange: move |e| on_change.call(e.value().parse().ok()),
            option { value: "", selected: value.is_none(), {ts!("Kategori yok", "No category")} }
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
    let is_private = use_signal(|| false);
    let overrides = use_signal(Vec::<Override>::new);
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
                overrides: overrides(),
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
        Modal { title: ts!("Kanal oluştur", "Create channel"), on_close,
            form { class: "stack", onsubmit: submit,
                fieldset { class: "kind-picker",
                    legend { {ts!("Kanal türü", "Channel type")} }
                    for k in ChannelKind::ALL.iter().copied() {
                        label { class: if kind() == k { "choice active" } else { "choice" },
                            input { r#type: "radio", name: "kind", checked: kind() == k, onchange: move |_| kind.set(k) }
                            Icon { glyph: channel_glyph(k) }
                            strong { "{k.label()}" }
                        }
                    }
                }
                label { {ts!("Kanal adı", "Channel name")}
                    input { value: "{name}", autofocus: true, maxlength: 100, placeholder: ts!("yeni-kanal", "new-channel"),
                        oninput: move |e| name.set(e.value()) }
                    if !preview().is_empty() && preview() != name() {
                        small { class: "muted", {t!("Şöyle kaydedilecek: {preview}", "Will be saved as: {preview}")} }
                    }
                }
                label { {ts!("Kategori", "Category")}
                    CategorySelect { categories: server.categories.clone(), value: category(), on_change: move |v| category.set(v) }
                }
                label { {ts!("Konu (isteğe bağlı)", "Topic (optional)")}
                    input { value: "{topic}", maxlength: 1024, oninput: move |e| topic.set(e.value()) }
                }
                ChannelAccess { server_id, roles: server.roles.clone(), kind: kind(), is_private, overrides }
                ErrorBox { message: error() }
                button { class: "primary", r#type: "submit", disabled: preview().is_empty(), {ts!("Oluştur", "Create")} }
            }
        }
    }
}

#[component]
fn EditChannelModal(channel: Channel, server: ServerDetail, on_close: EventHandler<()>, on_done: EventHandler<()>) -> Element {
    let mut name = use_signal(|| channel.name.clone());
    let mut topic = use_signal(|| channel.topic.clone().unwrap_or_default());
    let mut category = use_signal(|| channel.category_id);
    let is_private = use_signal(|| channel.is_private);
    let overrides = use_signal(|| channel.overrides.clone());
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
                overrides: Some(overrides()),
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
        Modal { title: ts!("Kanalı düzenle", "Edit channel"), on_close,
            form { class: "stack", onsubmit: submit,
                label { {ts!("Kanal adı", "Channel name")}
                    input { value: "{name}", maxlength: 100, oninput: move |e| name.set(e.value()) }
                }
                label { {ts!("Konu", "Topic")}
                    input { value: "{topic}", maxlength: 1024, oninput: move |e| topic.set(e.value()) }
                }
                label { {ts!("Kategori", "Category")}
                    CategorySelect { categories: server.categories.clone(), value: category(), on_change: move |v| category.set(v) }
                }
                ChannelAccess { server_id, roles: server.roles.clone(), kind: channel.kind, is_private, overrides }
                ErrorBox { message: error() }
                div { class: "row spread",
                    button { class: "danger", r#type: "button", onclick: delete,
                        if confirm_delete() { {ts!("Emin misin? Kanalı sil", "Are you sure? Delete channel")} } else { {ts!("Kanalı sil", "Delete channel")} }
                    }
                    button { class: "primary", r#type: "submit", {ts!("Kaydet", "Save")} }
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
        Modal { title: ts!("Kategori oluştur", "Create category"), on_close,
            form { class: "stack", onsubmit: submit,
                label { {ts!("Kategori adı", "Category name")}
                    input { value: "{name}", autofocus: true, maxlength: 50, oninput: move |e| name.set(e.value()) }
                }
                ErrorBox { message: error() }
                button { class: "primary", r#type: "submit", {ts!("Oluştur", "Create")} }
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
        Modal { title: ts!("Kategoriyi düzenle", "Edit category"), on_close,
            form { class: "stack", onsubmit: submit,
                label { {ts!("Kategori adı", "Category name")}
                    input { value: "{name}", maxlength: 50, oninput: move |e| name.set(e.value()) }
                }
                p { class: "muted", {ts!("Kategori silinirse içindeki kanallar silinmez, kategorisiz kalır.", "Deleting a category keeps its channels; they become uncategorized.")} }
                ErrorBox { message: error() }
                div { class: "row spread",
                    button { class: "danger", r#type: "button", onclick: delete,
                        if confirm_delete() { {ts!("Emin misin? Kategoriyi sil", "Are you sure? Delete category")} } else { {ts!("Kategoriyi sil", "Delete category")} }
                    }
                    button { class: "primary", r#type: "submit", {ts!("Kaydet", "Save")} }
                }
            }
        }
    }
}

#[component]
fn InviteModal(server_id: Uuid, server_name: String, on_close: EventHandler<()>) -> Element {
    let w = use_words();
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
        Modal { title: t!("{server_name} {0} davet et", "Invite to the {server_name} {0}", w.own_dat), on_close,
            div { class: "stack",
                label { {ts!("Davet bağlantısı", "Invite link")}
                    div { class: "row",
                        input { value: link().unwrap_or_else(|| ts!("Oluşturuluyor...", "Creating...").into()), readonly: true }
                        button { class: "primary", disabled: link().is_none(),
                            onclick: move |_| if let Some(l) = link() { copy_to_clipboard(&l); copied.set(true) },
                            if copied() { {ts!("Kopyalandı", "Copied")} } else { {ts!("Kopyala", "Copy")} }
                        }
                    }
                }
                div { class: "row",
                    label { {ts!("Geçerlilik süresi", "Expires after")}
                        select { onchange: move |e| expires.set(e.value()),
                            for (v, l) in [("1", ts!("1 saat", "1 hour")), ("24", ts!("1 gün", "1 day")), ("168", ts!("7 gün", "7 days")), ("720", ts!("30 gün", "30 days")), ("", ts!("Süresiz", "No time limit"))] {
                                option { value: v, selected: expires() == v, "{l}" }
                            }
                        }
                    }
                    label { {ts!("Kullanım sınırı", "Usage limit")}
                        select { onchange: move |e| max_uses.set(e.value()),
                            for (v, l) in [("", ts!("Sınırsız", "Unlimited")), ("1", ts!("1 kişi", "1 person")), ("5", ts!("5 kişi", "5 people")), ("10", ts!("10 kişi", "10 people")), ("100", ts!("100 kişi", "100 people"))] {
                                option { value: v, selected: max_uses() == v, "{l}" }
                            }
                        }
                    }
                }
                ErrorBox { message: error() }
                button { onclick: move |_| generate(), {ts!("Bu ayarlarla yeni bağlantı oluştur", "Create a new link with these settings")} }
            }
        }
    }
}
