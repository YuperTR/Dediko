//! Mesajın içindeki parçalar (alıntı, metin, dosyalar, tepkiler, işlemler).
//! Düzenler bunları kendi yerleşimlerine koyar.

use shared::t;
use shared::ts;
use dioxus::prelude::*;
use shared::{Attachment, AttachmentKind, LinkPreview, Message, Perm, Reply};
use uuid::Uuid;

use super::{
    chat::{Chat, PickerTarget},
    polls::PollView,
};
use crate::{
    api,
    components::{Avatar, Glyph, Icon, Markdown, PointMenu, QUICK_EMOJI, copy_to_clipboard, short_date},
    session::use_session,
    store::{Event, use_store},
};

/// Yanıtlanan mesaj. Tıklayınca o mesaja gider.
#[component]
pub fn ReplyQuote(reply: Reply) -> Element {
    let mut jump = use_store().jump;
    let place = use_context::<Chat>().spot().key();
    let id = reply.id;
    rsx! {
        button { class: "reply-quote", title: ts!("Yanıtlanan mesaja git", "Go to the replied message"), disabled: reply.author.is_none(), onclick: move |_| jump.set(Some((place, id))),
            match &reply.author {
                Some(a) => rsx! { strong { "{a.name()}" } span { class: "ellipsis", "{reply.summary}" } },
                None => rsx! { em { {ts!("Silinmiş mesaj", "Deleted message")} } },
            }
        }
    }
}

/// Mesajın metni ve dosyaları; düzenleniyorsa yazma kutusu.
#[component]
pub fn MessageContent(message: Message) -> Element {
    let store = use_store();
    let session = use_session();
    let chat = use_context::<Chat>();
    let me = session.read().me().map(|m| m.id);
    if message.deleted {
        return rsx! { div { class: "message-content muted", em { {ts!("Bu mesaj silindi", "This message was deleted")} } } };
    }
    if *chat.editing.read() == Some(message.id) {
        return rsx! { EditBox { message } };
    }
    rsx! {
        MessageTags { forwarded: message.forwarded, pinned: message.pinned, saved: store.is_saved(message.id) }
        if !message.content.is_empty() {
            div { class: "message-content",
                Markdown { content: message.content.clone(), people: message.mentions.clone(), roles: message.mention_roles.clone(), everyone: message.mentions_everyone, me }
                if message.edited_at.is_some() { small { class: "edited muted", {ts!(" (düzenlendi)", " (edited)")} } }
            }
        }
        if !message.attachments.is_empty() {
            div { class: "attachments",
                for a in message.attachments.iter().cloned() { AttachmentView { key: "{a.id}", attachment: a } }
            }
        }
        if message.poll.is_some() { PollView { message: message.clone() } }
        if let Some(id) = message.sticker.clone() { crate::components::StickerImage { id } }
        for p in message.previews.iter().cloned() { PreviewCard { key: "{p.url}", preview: p } }
    }
}

#[component]
fn MessageTags(forwarded: bool, pinned: bool, saved: bool) -> Element {
    if !(forwarded || pinned || saved) {
        return rsx! {};
    }
    rsx! {
        div { class: "message-tags muted",
            if forwarded { span { Icon { glyph: Glyph::Share, size: 13 } {ts!("İletildi", "Forwarded")} } }
            if pinned { span { Icon { glyph: Glyph::Pin, size: 13 } {ts!("Sabitlendi", "Pinned")} } }
            if saved { span { Icon { glyph: Glyph::Bookmark, size: 13 } {ts!("Kayıtlı", "Saved")} } }
        }
    }
}

/// Bağlantının başlığı, açıklaması ve resmi.
#[component]
fn PreviewCard(preview: LinkPreview) -> Element {
    rsx! {
        a { class: "link-preview", href: "{preview.url}", target: "_blank", rel: "noopener noreferrer",
            if let Some(image) = &preview.image_url { img { src: api::asset_url(image), alt: "" } }
            span { class: "link-preview-text",
                if let Some(site) = &preview.site_name { small { class: "muted", "{site}" } }
                strong { "{preview.title}" }
                if let Some(d) = &preview.description { small { class: "muted", "{d}" } }
            }
        }
    }
}

/// Mesajın "Diğer işlemler" menüsü.
#[component]
pub fn MessageMenu(message: Message, x: f64, y: f64) -> Element {
    let store = use_store();
    let chat = use_context::<Chat>();
    let (mut menu, mut forwarding) = (chat.menu, chat.forwarding);
    let (id, pinned, saved) = (message.id, message.pinned, store.is_saved(message.id));
    let content = message.content.clone();
    // `spawn_forever`: menü kapanınca istek iptal olmasın.
    rsx! {
        PointMenu { label: ts!("Mesaj işlemleri", "Message actions"), x, y, on_close: move |_| menu.set(None),
            if message.poll.is_none() {
                button { onclick: { let m = message.clone(); move |_| { forwarding.set(Some(m.clone())); menu.set(None) } },
                    Icon { glyph: Glyph::Share, size: 18 } {ts!("İlet", "Forward")} }
            }
            button {
                onclick: move |_| {
                    menu.set(None);
                    dioxus::core::spawn_forever(async move {
                        match api::bookmark(id, !saved).await {
                            Ok(()) => store.apply(Event::BookmarkUpdated { message_id: id, saved: !saved }),
                            Err(e) => chat.notify(e.message),
                        }
                    });
                },
                Icon { glyph: Glyph::Bookmark, size: 18 } if saved { {ts!("Kayıtlardan çıkar", "Remove from saved")} } else { {ts!("Kaydet", "Save")} } }
            if chat.can_pin() {
                button {
                    onclick: move |_| {
                        menu.set(None);
                        dioxus::core::spawn_forever(async move {
                            match api::pin(id, !pinned).await {
                                Ok(m) => store.apply(Event::MessageUpdated(m)),
                                Err(e) => chat.notify(e.message),
                            }
                        });
                    },
                    Icon { glyph: Glyph::Pin, size: 18 } if pinned { {ts!("Sabitlemeyi kaldır", "Unpin")} } else { {ts!("Sabitle", "Pin")} } }
            }
            if !content.is_empty() {
                button { onclick: move |_| { copy_to_clipboard(&content); menu.set(None) }, Icon { glyph: Glyph::Copy, size: 18 } {ts!("Metni kopyala", "Copy text")} }
            }
        }
    }
}

#[component]
fn AttachmentView(attachment: Attachment) -> Element {
    let mut lightbox = use_context::<Chat>().lightbox;
    let url = api::file_url(attachment.id);
    let name = attachment.name.clone();
    if let Some(note) = attachment.voice.clone() {
        return rsx! { super::voice::VoicePlayer { src: url, note } };
    }
    match attachment.kind() {
        AttachmentKind::Voice => rsx! {},
        AttachmentKind::Image => rsx! {
            button { class: "attachment-image", title: "{name}", aria_label: t!("Resmi büyüt: {name}", "Enlarge image: {name}"),
                onclick: { let a = attachment.clone(); move |_| lightbox.set(Some(a.clone())) },
                img { src: "{url}", alt: "{name}", width: attachment.width.map(|w| w.to_string()), height: attachment.height.map(|h| h.to_string()) }
            }
        },
        AttachmentKind::Video => rsx! { video { class: "attachment-video", src: "{url}", controls: true, preload: "metadata", title: "{name}" } },
        AttachmentKind::Audio => rsx! {
            div { class: "attachment-audio", small { class: "muted ellipsis", "{name}" } audio { src: "{url}", controls: true, preload: "metadata" } }
        },
        AttachmentKind::File => rsx! {
            a { class: "attachment-file", href: "{url}", download: "{name}", title: t!("İndir: {name}", "Download: {name}"),
                Icon { glyph: Glyph::File, size: 26 }
                span { class: "member-text",
                    span { class: "member-name", "{name}" }
                    small { class: "muted", {file_size(attachment.size)} }
                }
                Icon { glyph: Glyph::Download, size: 18 }
            }
        },
    }
}

pub fn file_size(bytes: i64) -> String {
    let b = bytes as f64;
    match bytes {
        ..1024 => t!("{bytes} bayt", "{bytes} bytes"),
        1024..1_048_576 => format!("{:.0} KB", b / 1024.0),
        _ => format!("{:.1} MB", b / 1_048_576.0).replace('.', ","),
    }
}

#[component]
pub fn Reactions(message: Message) -> Element {
    let store = use_store();
    let session = use_session();
    let chat = use_context::<Chat>();
    let Some(me) = session.read().me().map(|m| m.id) else { return rsx! {} };
    if message.reactions.is_empty() {
        return rsx! {};
    }
    let can_react = chat.can(Perm::AddReactions);
    let people = chat.people(store);
    let name = |id: &Uuid| {
        if *id == me {
            return ts!("Sen", "You").to_string();
        }
        people.iter().find(|p| p.id == *id).map_or(ts!("Eski üye", "Former member").into(), |p| p.name().to_string())
    };
    let id = message.id;
    let channel = message.channel_id;
    rsx! {
        div { class: "reactions",
            for r in message.reactions.iter().cloned() {
                {
                    let mine = r.users.contains(&me);
                    let who = r.users.iter().map(name).collect::<Vec<_>>().join(", ");
                    let emoji = r.emoji.clone();
                    rsx! {
                        button { key: "{r.emoji}", class: if mine { "reaction mine" } else { "reaction" }, title: "{who}", aria_pressed: mine, disabled: !mine && !can_react,
                            onclick: move |_| chat.react(store, channel, id, emoji.clone(), !mine),
                            span { "{r.emoji}" }
                            span { "{r.users.len()}" }
                        }
                    }
                }
            }
        }
    }
}

pub fn reply_count(n: i64) -> String {
    if n == 1 { ts!("1 yanıt", "1 reply").into() } else { t!("{n} yanıt", "{n} replies") }
}

/// Mesajın altındaki yanıt dizisini açan düğme.
#[component]
pub fn ThreadLink(message: Message) -> Element {
    let store = use_store();
    let chat = use_context::<Chat>();
    let Some(thread) = message.thread.filter(|_| chat.thread.is_none()) else { return rsx! {} };
    let (channel, root) = (message.channel_id, message.id);
    let unread = store.unread_in(root).0;
    rsx! {
        button { class: if unread > 0 { "thread-link unread" } else { "thread-link" }, title: ts!("Yanıt dizisini aç", "Open thread"), onclick: move |_| store.open_thread(channel, root),
            span { class: "thread-people",
                for p in thread.people { Avatar { key: "{p.id}", name: p.name().to_string(), url: p.avatar_url.clone(), size: 20 } }
            }
            strong { {reply_count(thread.count)} }
            if unread > 0 { span { class: "badge", {t!("{unread} yeni", "{unread} new")} } }
            small { class: "muted", {t!("Son yanıt: {0}", "Last reply: {0}", short_date(thread.last_at))} }
        }
    }
}

/// Mesajın üzerine gelince çıkan işlemler.
#[component]
pub fn MessageActions(message: Message, mine: bool) -> Element {
    let store = use_store();
    let session = use_session();
    let chat = use_context::<Chat>();
    let (mut replying, mut editing, mut deleting, mut picker) = (chat.replying, chat.editing, chat.deleting, chat.picker);
    let me = session.read().me().map(|m| m.id);
    let can_write = *chat.can_write.read();
    let can_delete = mine || chat.can(Perm::ManageMessages);
    let (id, channel) = (message.id, message.channel_id);
    if message.deleted {
        return rsx! {};
    }
    let reacted = |e: &str| message.reactions.iter().any(|r| r.emoji == e && me.is_some_and(|me| r.users.contains(&me)));

    rsx! {
        div { class: "message-actions", role: "group", aria_label: ts!("Mesaj işlemleri", "Message actions"),
            if chat.can(Perm::AddReactions) {
                for e in QUICK_EMOJI.iter().take(3) {
                    {
                        let on = !reacted(e);
                        rsx! { button { key: "{e}", class: "icon-button quick-emoji", title: t!("{e} tepkisi", "React with {e}"), onclick: move |_| chat.react(store, channel, id, e.to_string(), on), "{e}" } }
                    }
                }
                button { class: "icon-button", title: ts!("Tepki ekle", "Add reaction"),
                    onclick: move |e: MouseEvent| { let p = e.client_coordinates(); picker.set(Some((PickerTarget::Message(id), p.x, p.y))) },
                    Icon { glyph: Glyph::Smile, size: 18 } }
            }
            if can_write {
                button { class: "icon-button", title: ts!("Yanıtla", "Reply"),
                    onclick: { let m = message.clone(); move |_| { replying.set(Some(m.clone())); chat.focus_composer() } },
                    Icon { glyph: Glyph::Reply, size: 18 } }
            }
            if chat.thread.is_none() && (can_write || message.thread.is_some()) {
                button { class: "icon-button", title: ts!("Dizide yanıtla", "Reply in thread"), onclick: move |_| store.open_thread(channel, id), Icon { glyph: Glyph::Thread, size: 18 } }
            }
            if mine && can_write && message.poll.is_none() && message.sticker.is_none() {
                button { class: "icon-button", title: ts!("Düzenle", "Edit"), onclick: move |_| editing.set(Some(id)), Icon { glyph: Glyph::Pencil, size: 18 } }
            }
            button { class: "icon-button", title: ts!("Diğer işlemler", "More actions"),
                onclick: { let (m, mut menu) = (message.clone(), chat.menu); move |e: MouseEvent| { let p = e.client_coordinates(); menu.set(Some((m.clone(), p.x, p.y))) } },
                Icon { glyph: Glyph::More, size: 18 } }
            if can_delete {
                button { class: "icon-button delete", title: ts!("Sil", "Delete"),
                    onclick: { let m = message.clone(); move |_| deleting.set(Some(m.clone())) },
                    Icon { glyph: Glyph::Trash, size: 18 } }
            }
        }
    }
}

/// Mesajı yerinde düzenleme. Metin tamamen silinirse mesajı silmek istenip istenmediği sorulur.
#[component]
fn EditBox(message: Message) -> Element {
    let store = use_store();
    let chat = use_context::<Chat>();
    let (mut editing, mut deleting) = (chat.editing, chat.deleting);
    let mut text = use_signal(|| message.content.clone());
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let id = message.id;

    let mut close = move || {
        editing.set(None);
        chat.focus_composer();
    };
    let save = use_callback(move |_: ()| {
        if busy() {
            return;
        }
        let content = text();
        if content.trim().is_empty() && message.attachments.is_empty() {
            deleting.set(Some(message.clone()));
            return close();
        }
        if content == message.content {
            return close();
        }
        busy.set(true);
        spawn(async move {
            match api::edit_message(id, content).await {
                Ok(m) => {
                    store.apply(Event::MessageUpdated(m));
                    close();
                }
                Err(e) => {
                    error.set(Some(e.message));
                    busy.set(false);
                }
            }
        });
    });
    let rows = text().split('\n').count().clamp(1, 10);

    rsx! {
        form { class: "edit-box", onsubmit: move |e: FormEvent| { e.prevent_default(); save.call(()) },
            textarea { value: "{text}", rows: "{rows}", aria_label: ts!("Mesajı düzenle", "Edit message"),
                onmounted: move |_| { document::eval(&format!("const t = document.querySelector('{}'); t?.focus(); t?.setSelectionRange(t.value.length, t.value.length)", chat.selector(".edit-box textarea"))); },
                oninput: move |e| text.set(e.value()),
                onkeydown: move |e: KeyboardEvent| match e.key() {
                    Key::Enter if !e.modifiers().shift() => { e.prevent_default(); save.call(()) }
                    Key::Escape => { e.stop_propagation(); close() }
                    _ => {}
                },
            }
            small { class: "muted",
                {ts!("Vazgeçmek için Esc, ", "Esc to ")}
                button { class: "link-button", r#type: "button", onclick: move |_| close(), {ts!("iptal", "cancel")} }
                {ts!(" · Kaydetmek için Enter, ", " · Enter to ")}
                button { class: "link-button", r#type: "submit", disabled: busy(), {ts!("kaydet", "save")} }
            }
            if let Some(e) = error() { small { class: "err", "{e}" } }
        }
    }
}
