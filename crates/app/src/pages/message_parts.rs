//! Mesajın içindeki parçalar (alıntı, metin, dosyalar, tepkiler, işlemler).
//! Düzenler bunları kendi yerleşimlerine koyar.

use dioxus::prelude::*;
use shared::{Attachment, AttachmentKind, Message, Perm, Reply};
use uuid::Uuid;

use super::chat::{Chat, PickerTarget};
use crate::{
    api,
    components::{Glyph, Icon, Markdown, QUICK_EMOJI},
    session::use_session,
    store::{Event, use_store},
};

/// Yanıtlanan mesaj. Tıklayınca o mesaja gider.
#[component]
pub fn ReplyQuote(reply: Reply) -> Element {
    let chat = use_context::<Chat>();
    let id = reply.id;
    rsx! {
        button { class: "reply-quote", title: "Yanıtlanan mesaja git", disabled: reply.author.is_none(), onclick: move |_| chat.jump_to(id),
            match &reply.author {
                Some(a) => rsx! { strong { "{a.name()}" } span { class: "ellipsis", "{reply.summary}" } },
                None => rsx! { em { "Silinmiş mesaj" } },
            }
        }
    }
}

/// Mesajın metni ve dosyaları; düzenleniyorsa yazma kutusu.
#[component]
pub fn MessageContent(message: Message) -> Element {
    let session = use_session();
    let chat = use_context::<Chat>();
    let me = session.read().me().map(|m| m.id);
    if *chat.editing.read() == Some(message.id) {
        return rsx! { EditBox { message } };
    }
    rsx! {
        if !message.content.is_empty() {
            div { class: "message-content",
                Markdown { content: message.content.clone(), people: message.mentions.clone(), roles: message.mention_roles.clone(), everyone: message.mentions_everyone, me }
                if message.edited_at.is_some() { small { class: "edited muted", " (düzenlendi)" } }
            }
        }
        if !message.attachments.is_empty() {
            div { class: "attachments",
                for a in message.attachments.iter().cloned() { AttachmentView { key: "{a.id}", attachment: a } }
            }
        }
    }
}

#[component]
fn AttachmentView(attachment: Attachment) -> Element {
    let mut lightbox = use_context::<Chat>().lightbox;
    let url = api::file_url(attachment.id);
    let name = attachment.name.clone();
    match attachment.kind() {
        AttachmentKind::Image => rsx! {
            button { class: "attachment-image", title: "{name}", aria_label: "Resmi büyüt: {name}",
                onclick: { let a = attachment.clone(); move |_| lightbox.set(Some(a.clone())) },
                img { src: "{url}", alt: "{name}", width: attachment.width.map(|w| w.to_string()), height: attachment.height.map(|h| h.to_string()) }
            }
        },
        AttachmentKind::Video => rsx! { video { class: "attachment-video", src: "{url}", controls: true, preload: "metadata", title: "{name}" } },
        AttachmentKind::Audio => rsx! {
            div { class: "attachment-audio", small { class: "muted ellipsis", "{name}" } audio { src: "{url}", controls: true, preload: "metadata" } }
        },
        AttachmentKind::File => rsx! {
            a { class: "attachment-file", href: "{url}", download: "{name}", title: "İndir: {name}",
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
        ..1024 => format!("{bytes} bayt"),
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
            return "Sen".to_string();
        }
        people.iter().find(|p| p.id == *id).map_or("Eski üye".into(), |p| p.name().to_string())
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
    let reacted = |e: &str| message.reactions.iter().any(|r| r.emoji == e && me.is_some_and(|me| r.users.contains(&me)));

    rsx! {
        div { class: "message-actions", role: "group", aria_label: "Mesaj işlemleri",
            if chat.can(Perm::AddReactions) {
                for e in QUICK_EMOJI.iter().take(3) {
                    {
                        let on = !reacted(e);
                        rsx! { button { key: "{e}", class: "icon-button quick-emoji", title: "{e} tepkisi", onclick: move |_| chat.react(store, channel, id, e.to_string(), on), "{e}" } }
                    }
                }
                button { class: "icon-button", title: "Tepki ekle",
                    onclick: move |e: MouseEvent| { let p = e.client_coordinates(); picker.set(Some((PickerTarget::Message(id), p.x, p.y))) },
                    Icon { glyph: Glyph::Smile, size: 18 } }
            }
            if can_write {
                button { class: "icon-button", title: "Yanıtla",
                    onclick: { let m = message.clone(); move |_| { replying.set(Some(m.clone())); focus_composer() } },
                    Icon { glyph: Glyph::Reply, size: 18 } }
            }
            if mine && can_write {
                button { class: "icon-button", title: "Düzenle", onclick: move |_| editing.set(Some(id)), Icon { glyph: Glyph::Pencil, size: 18 } }
            }
            if can_delete {
                button { class: "icon-button delete", title: "Sil",
                    onclick: { let m = message.clone(); move |_| deleting.set(Some(m.clone())) },
                    Icon { glyph: Glyph::Trash, size: 18 } }
            }
        }
    }
}

pub fn focus_composer() {
    document::eval("document.querySelector('.composer textarea')?.focus()");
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
        focus_composer();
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
            textarea { value: "{text}", rows: "{rows}", aria_label: "Mesajı düzenle",
                onmounted: move |_| { document::eval("const t = document.querySelector('.edit-box textarea'); t?.focus(); t?.setSelectionRange(t.value.length, t.value.length)"); },
                oninput: move |e| text.set(e.value()),
                onkeydown: move |e: KeyboardEvent| match e.key() {
                    Key::Enter if !e.modifiers().shift() => { e.prevent_default(); save.call(()) }
                    Key::Escape => { e.stop_propagation(); close() }
                    _ => {}
                },
            }
            small { class: "muted",
                "Vazgeçmek için Esc, "
                button { class: "link-button", r#type: "button", onclick: move |_| close(), "iptal" }
                " · Kaydetmek için Enter, "
                button { class: "link-button", r#type: "submit", disabled: busy(), "kaydet" }
            }
            if let Some(e) = error() { small { class: "err", "{e}" } }
        }
    }
}
