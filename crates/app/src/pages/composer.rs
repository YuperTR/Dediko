//! Mesaj yazma kutusu: metin, yanıt, dosyalar, emoji ve @anma önerileri.

use shared::t;
use shared::ts;
use dioxus::{html::FileData, prelude::*};
use shared::{ATTACHMENT_MAX_BYTES, ATTACHMENTS_PER_MESSAGE, Attachment, Perm, PublicUser, Role, search_key};
use uuid::Uuid;

use super::{
    chat::{Chat, PickerTarget},
    message_parts::file_size,
    voice::VoiceRecorder,
};
use crate::{
    api,
    components::{Avatar, Glyph, Icon, read_file},
    layouts::{Ui, use_ui},
    session::use_session,
    store::use_store,
};

/// Gönderilmek üzere eklenmiş dosya.
#[derive(Debug, Clone, PartialEq)]
pub struct Upload {
    pub key: usize,
    pub name: String,
    pub size: i64,
    pub state: UploadState,
}

#[derive(Debug, Clone, PartialEq)]
pub enum UploadState {
    Uploading,
    Done(Attachment),
    Failed(String),
}

impl Chat {
    /// Seçilen ya da sürüklenen dosyaları hemen yüklemeye başlar.
    pub fn add_files(self, files: Vec<FileData>) {
        let mut uploads = self.uploads;
        for file in files {
            let count = uploads.peek().len();
            if count >= ATTACHMENTS_PER_MESSAGE {
                return self.notify(t!("Bir mesaja en fazla {ATTACHMENTS_PER_MESSAGE} dosya eklenebilir.", "A message can have at most {ATTACHMENTS_PER_MESSAGE} files."));
            }
            let key = uploads.peek().last().map_or(0, |u| u.key + 1);
            let (name, size) = (file.name(), file.size() as i64);
            let too_big = size > ATTACHMENT_MAX_BYTES as i64;
            let state = if too_big { UploadState::Failed(ts!("En fazla 25 MB olabilir", "25 MB at most").into()) } else { UploadState::Uploading };
            uploads.write().push(Upload { key, name: name.clone(), size, state });
            if too_big {
                continue;
            }
            spawn(async move {
                let result = match read_file(&file).await {
                    Ok(bytes) => api::upload_file(name, bytes, file.content_type().unwrap_or_default()).await.map_err(|e| e.message),
                    Err(e) => Err(e),
                };
                let found = uploads.peek().iter().position(|u| u.key == key);
                match (found, result) {
                    (Some(i), Ok(a)) => uploads.write()[i].state = UploadState::Done(a),
                    (Some(i), Err(e)) => uploads.write()[i].state = UploadState::Failed(e),
                    // Yüklenirken listeden çıkarılmış.
                    (None, Ok(a)) => {
                        let _ = api::delete_file(a.id).await;
                    }
                    (None, Err(_)) => {}
                }
            });
        }
        self.focus_composer();
    }

    fn remove_upload(self, key: usize) {
        let mut uploads = self.uploads;
        let Some(i) = uploads.peek().iter().position(|u| u.key == key) else { return };
        if let UploadState::Done(a) = uploads.write().remove(i).state {
            spawn(async move {
                let _ = api::delete_file(a.id).await;
            });
        }
    }
}

/// İmleçten önce yazılmakta olan "@ad": (başladığı yer, yazılan kısım). Konumlar karakter sayısıdır.
fn mention_token(text: &str, cursor: usize) -> Option<(usize, String)> {
    let before: Vec<char> = text.chars().take(cursor).collect();
    let at = before.iter().rposition(|c| *c == '@')?;
    if at > 0 && (before[at - 1].is_alphanumeric() || before[at - 1] == '_') {
        return None;
    }
    let token = &before[at + 1..];
    (token.len() <= 32 && token.iter().all(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | '-'))).then(|| (at, token.iter().collect()))
}

/// Yazma kutusundaki imlecin yeri (karakter olarak). Tarayıcı UTF-16 birimi sayar.
async fn caret(chat: Chat, text: &str) -> usize {
    let units = document::eval(&format!("return document.querySelector('{}')?.selectionStart ?? 0", chat.selector(".composer textarea"))).join::<usize>().await.unwrap_or(usize::MAX);
    let mut seen = 0;
    text.chars().take_while(|c| { seen += c.len_utf16(); seen <= units }).count()
}

fn set_caret(chat: Chat, text: &str, at: usize) {
    let units: usize = text.chars().take(at).map(char::len_utf16).sum();
    // Yeni metin kutuya yazıldıktan sonra.
    document::eval(&format!(
        "await new Promise(r => requestAnimationFrame(r)); const t = document.querySelector('{}'); t?.focus(); t?.setSelectionRange({units}, {units})",
        chat.selector(".composer textarea")
    ));
}

#[derive(Debug, Clone, PartialEq)]
enum Suggestion {
    Everyone,
    Person(PublicUser),
    Role(Role),
}

#[component]
pub fn Composer(placeholder: String) -> Element {
    let store = use_store();
    let session = use_session();
    let chat = use_context::<Chat>();
    let (mut uploads, mut replying, mut editing, mut picker) = (chat.uploads, chat.replying, chat.editing, chat.picker);
    let mut stickers = use_signal(|| None::<(f64, f64)>);
    let mut polling = chat.polling;
    let mut text = use_signal(String::new);
    let mut cursor = use_signal(|| 0usize);
    let mut selected = use_signal(|| 0usize);
    // Esc ile kapatılan önerinin başladığı yer.
    let mut dismissed = use_signal(|| None::<usize>);
    let me: Option<Uuid> = session.read().me().map(|m| m.id);

    // "Yazıyor" en fazla birkaç saniyede bir gönderilir; ayar kapalıysa hiç gönderilmez.
    let mut last_typing = use_signal(|| 0i64);
    let mut tell_typing = move || {
        let on = session.peek().me().is_some_and(|m| m.settings.show_typing);
        let now = chrono::Utc::now().timestamp_millis();
        if on && now - *last_typing.peek() > 3000 {
            last_typing.set(now);
            spawn(async move {
                let _ = api::typing(chat.id, chat.thread).await;
            });
        }
    };

    let uploading = uploads.read().iter().any(|u| u.state == UploadState::Uploading);
    let over = text.read().chars().count() > shared::MESSAGE_MAX;
    let has_files = uploads.read().iter().any(|u| matches!(u.state, UploadState::Done(_)));
    let ready = !uploading && !over && (has_files || !text.read().trim().is_empty());

    let send = use_callback(move |_: ()| {
        let files: Vec<Attachment> =
            uploads.peek().iter().filter_map(|u| if let UploadState::Done(a) = &u.state { Some(a.clone()) } else { None }).collect();
        let Ok(content) = shared::clean_message(&text.peek(), !files.is_empty()) else { return };
        if uploads.peek().iter().any(|u| u.state == UploadState::Uploading) {
            return;
        }
        let reply_to = replying.peek().as_ref().map(|m| m.id);
        store.send_message(chat.spot(), content, reply_to, files);
        text.set(String::new());
        cursor.set(0);
        uploads.set(vec![]);
        replying.set(None);
        // Gönderilen mesaj göstergeyi kaldırır; sıradaki mesajda hemen yeniden çıksın.
        last_typing.set(0);
        chat.sent();
    });

    let can_record = chat.can(Perm::AttachFiles);
    // Kanca koşula bağlı çağrılmaz: izin değişince sıra bozulur ve uygulama çöker.
    let ui = use_ui();
    let mic_first = can_record && ui == Ui::Chat;
    let mut recording = use_signal(|| false);
    let send_voice = move |a: Attachment| {
        store.send_message(chat.spot(), String::new(), replying.peek().as_ref().map(|m| m.id), vec![a]);
        recording.set(false);
        replying.set(None);
        chat.sent();
        chat.focus_composer();
    };

    // @ önerileri
    let token = mention_token(&text.read(), cursor()).filter(|(at, _)| dismissed() != Some(*at));
    let suggestions: Vec<Suggestion> = match &token {
        None => vec![],
        Some((_, typed)) => {
            let q = search_key(typed);
            let people = chat.people(store).into_iter().filter(|p| Some(p.id) != me);
            let mut list: Vec<_> = people
                .filter(|p| search_key(&p.username).starts_with(&q) || search_key(p.name()).contains(&q))
                .take(8)
                .map(Suggestion::Person)
                .collect();
            let roles = chat.roles(store).into_iter().filter(|r| r.handle().starts_with(&q) || search_key(&r.name).contains(&q));
            list.extend(roles.take(5).map(Suggestion::Role));
            if "herkes".starts_with(&q) && chat.can(Perm::MentionEveryone) {
                list.push(Suggestion::Everyone);
            }
            list
        }
    };
    let picked = selected().min(suggestions.len().saturating_sub(1));

    // İmlecin yerine metin koyar; `from` verilirse oradan imlece kadar olan kısmın yerine.
    let mut insert = move |from: Option<usize>, at: usize, piece: &str| {
        let old = text();
        let from = from.unwrap_or(at);
        let new: String = old.chars().take(from).chain(piece.chars()).chain(old.chars().skip(at)).collect();
        let end = from + piece.chars().count();
        set_caret(chat, &new, end);
        text.set(new);
        cursor.set(end);
        selected.set(0);
    };
    let mut choose = {
        let token = token.clone();
        move |s: &Suggestion| {
            let Some((at, _)) = token else { return };
            let name = match s {
                Suggestion::Everyone => "herkes".to_string(),
                Suggestion::Person(p) => p.username.clone(),
                Suggestion::Role(r) => r.handle(),
            };
            insert(Some(at), cursor(), &format!("@{name} "));
        }
    };

    let rows = text.read().split('\n').count().clamp(1, 10);

    rsx! {
        form { class: "composer",
            onsubmit: move |e: FormEvent| { e.prevent_default(); send.call(()) },
            if let Some(m) = replying() {
                div { class: "composer-reply",
                    Icon { glyph: Glyph::Reply, size: 16 }
                    span { class: "ellipsis", strong { "{m.author.name()}" } " {m.summary()}" }
                    button { class: "icon-button", r#type: "button", title: ts!("Yanıtlamaktan vazgeç", "Cancel reply"), onclick: move |_| replying.set(None), Icon { glyph: Glyph::Close, size: 16 } }
                }
            }
            if !uploads.read().is_empty() {
                div { class: "upload-list",
                    for u in uploads() {
                        div { key: "{u.key}", class: if matches!(u.state, UploadState::Failed(_)) { "upload failed" } else { "upload" },
                            match &u.state {
                                UploadState::Done(a) if a.kind() == shared::AttachmentKind::Image => rsx! { img { src: api::file_url(a.id), alt: "" } },
                                _ => rsx! { Icon { glyph: Glyph::File, size: 24 } },
                            }
                            div { class: "member-text",
                                span { class: "member-name", "{u.name}" }
                                small { class: "muted",
                                    match &u.state {
                                        UploadState::Uploading => ts!("Yükleniyor...", "Loading...").to_string(),
                                        UploadState::Done(_) => file_size(u.size),
                                        UploadState::Failed(e) => e.clone(),
                                    }
                                }
                            }
                            button { class: "icon-button", r#type: "button", title: ts!("Dosyayı çıkar", "Remove file"), onclick: move |_| chat.remove_upload(u.key), Icon { glyph: Glyph::Close, size: 16 } }
                        }
                    }
                }
            }
            if !suggestions.is_empty() {
                div { class: "mention-list", role: "listbox", aria_label: ts!("Kişi öner", "Suggestions"),
                    for (i, s) in suggestions.iter().cloned().enumerate() {
                        button { key: "{i}", r#type: "button", role: "option", aria_selected: i == picked, class: if i == picked { "active" },
                            // Odak yazma kutusunda kalsın.
                            onmousedown: move |e| e.prevent_default(),
                            onclick: { let mut choose = choose.clone(); let s = s.clone(); move |_| choose(&s) },
                            match &s {
                                Suggestion::Everyone => rsx! { Icon { glyph: Glyph::Megaphone, size: 24 } strong { "@herkes" } small { class: "muted", {ts!("Buradaki herkese haber ver", "Notify everyone here")} } },
                                Suggestion::Role(r) => rsx! {
                                    span { class: "role-dot", style: r.color.as_ref().map(|c| format!("--role: {c};")) }
                                    strong { "@{r.name}" } small { class: "muted", {ts!("Bu roldeki herkese haber ver", "Notify everyone with this role")} }
                                },
                                Suggestion::Person(p) => rsx! {
                                    Avatar { name: p.name().to_string(), url: p.avatar_url.clone(), size: 24 }
                                    strong { "{p.name()}" } small { class: "muted", "@{p.username}" }
                                },
                            }
                        }
                    }
                }
            }
            if recording() {
                VoiceRecorder { on_close: move |_| { recording.set(false); chat.focus_composer() }, on_sent: send_voice }
            } else {
            div { class: "composer-tools",
                if chat.can(Perm::AttachFiles) {
                    label { class: "icon-button attach-button", title: ts!("Dosya ekle", "Attach file"),
                        Icon { glyph: Glyph::Clip }
                        input { r#type: "file", multiple: true, aria_label: ts!("Dosya ekle", "Attach file"),
                            onchange: move |e| {
                                chat.add_files(e.files());
                                // Aynı dosya yeniden seçilebilsin.
                                document::eval(&format!("document.querySelector('{}').value = ''", chat.selector(".attach-button input")));
                            },
                        }
                    }
                }
                if can_record && !mic_first {
                    button { class: "icon-button", r#type: "button", title: ts!("Sesli mesaj", "Voice message"), onclick: move |_| recording.set(true), Icon { glyph: Glyph::Mic } }
                }
                button { class: "icon-button", r#type: "button", title: ts!("Anket oluştur", "Create poll"), onclick: move |_| polling.set(true), Icon { glyph: Glyph::Poll } }
                button { class: "icon-button", r#type: "button", title: ts!("Emoji ekle", "Add emoji"),
                    onclick: move |e: MouseEvent| { let p = e.client_coordinates(); picker.set(Some((PickerTarget::Composer, p.x, p.y))) },
                    Icon { glyph: Glyph::Smile } }
                button { class: "icon-button sticker-button", r#type: "button", title: ts!("Çıkartma gönder", "Send a sticker"),
                    onclick: move |e: MouseEvent| { let p = e.client_coordinates(); stickers.set(Some((p.x, p.y))) },
                    Icon { glyph: Glyph::Sticker } }
            }
            textarea {
                value: "{text}", rows: "{rows}", autofocus: true,
                placeholder: "{placeholder}", aria_label: "{placeholder}",
                oninput: move |e| async move {
                    let value = e.value();
                    text.set(value.clone());
                    if !value.trim().is_empty() { tell_typing() }
                    selected.set(0);
                    let at = caret(chat, &value).await;
                    cursor.set(at);
                    if mention_token(&value, at).map(|t| t.0) != dismissed() { dismissed.set(None) }
                },
                // Enter gönderir, Shift+Enter yeni satır. Öneri açıkken oklar ve Enter öneriyi seçer.
                onkeydown: move |e: KeyboardEvent| {
                    let open = !suggestions.is_empty();
                    match e.key() {
                        Key::ArrowDown if open => { e.prevent_default(); selected.set((picked + 1) % suggestions.len()) }
                        Key::ArrowUp if open => { e.prevent_default(); selected.set((picked + suggestions.len() - 1) % suggestions.len()) }
                        Key::Enter | Key::Tab if open && !e.modifiers().shift() => { e.prevent_default(); choose(&suggestions[picked]) }
                        Key::Escape if open => dismissed.set(token.as_ref().map(|t| t.0)),
                        Key::Escape => replying.set(None),
                        Key::Enter if !e.modifiers().shift() => { e.prevent_default(); send.call(()) }
                        // Boş kutuda yukarı ok, son mesajımı düzenler.
                        Key::ArrowUp if text.peek().is_empty() => {
                            let last = store.messages.peek().get(&chat.spot().key())
                                .and_then(|l| l.items.iter().rev().find(|m| Some(m.author.id) == me && m.poll.is_none() && m.sticker.is_none() && !m.deleted).map(|m| m.id));
                            if last.is_some() { e.prevent_default(); editing.set(last) }
                        }
                        _ => {}
                    }
                },
            }
            // Sohbet düzeninde kutu boşken gönder düğmesinin yerinde mikrofon durur.
            if mic_first && text.read().is_empty() && uploads.read().is_empty() {
                button { class: "primary send-button", r#type: "button", title: ts!("Sesli mesaj kaydet", "Record voice message"), onclick: move |_| recording.set(true), Icon { glyph: Glyph::Mic } }
            } else {
            button { class: "primary send-button", r#type: "submit", title: ts!("Gönder", "Send"), disabled: !ready,
                onmousedown: move |e| e.prevent_default(),
                Icon { glyph: Glyph::Send }
            }
            }
            }
            if !recording() { small { class: "muted composer-hint", {ts!("Enter ile gönder, Shift+Enter ile yeni satır", "Enter to send, Shift+Enter for a new line")} } }
            if over { small { class: "err", "{text.read().chars().count()} / {shared::MESSAGE_MAX}" } }
        }
        if let Some((x, y)) = stickers() {
            crate::components::StickerPicker { x, y, on_close: move |_| stickers.set(None),
                on_pick: move |id: String| {
                    stickers.set(None);
                    store.send_sticker(chat.spot(), replying.peek().as_ref().map(|m| m.id), id);
                    replying.set(None);
                    chat.sent();
                    chat.focus_composer();
                }
            }
        }
        if let Some((PickerTarget::Composer, x, y)) = picker() {
            crate::components::EmojiPicker { x, y, on_close: move |_| picker.set(None),
                on_pick: move |emoji: String| {
                    picker.set(None);
                    async move { let at = caret(chat, &text.peek().clone()).await; insert(None, at, &emoji) }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::mention_token;

    #[test]
    fn mention_tokens() {
        assert_eq!(mention_token("selam @ay", 9), Some((6, "ay".into())));
        assert_eq!(mention_token("selam @ay nasıl", 9), Some((6, "ay".into())));
        assert_eq!(mention_token("@", 1), Some((0, "".into())));
        assert_eq!(mention_token("a@b", 3), None);
        assert_eq!(mention_token("@ay ve", 6), None);
        assert_eq!(mention_token("ay", 2), None);
    }
}
