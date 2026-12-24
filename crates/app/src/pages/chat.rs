//! Mesaj listesi ve mesaj yazma kutusu. Tek tek mesajları (balon, düz satır)
//! seçili düzen çizer (`layouts::MessageRow`).

use shared::ts;
use chrono::{DateTime, Duration, Local, Utc};
use dioxus::prelude::*;
use shared::{t, Attachment, Channel, ChannelKind, Message, Perm, Permissions, PublicUser, Role};
use uuid::Uuid;

use super::{
    composer::{Composer, Upload},
    forward::ForwardModal,
    message_parts::MessageMenu,
    polls::PollModal,
};
use crate::{
    api,
    components::{EmojiPicker, Glyph, Icon, Markdown, Modal},
    layouts::MessageRow,
    session::use_session,
    store::{Event, PendingMessage, Spot, Store, use_store},
};

/// Aynı kişinin bu kadar süre içindeki ardışık mesajları tek grupta gösterilir.
const GROUP_WINDOW_MINUTES: i64 = 7;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PickerTarget {
    Composer,
    Message(Uuid),
}

/// Açık sohbetin geçici durumu. Mesajlar ve yazma kutusu context'ten alır.
#[derive(Clone, Copy, PartialEq)]
pub struct Chat {
    /// Kanal ya da DM sohbeti.
    pub id: Uuid,
    /// Yanıt dizisindeyse dizinin ilk mesajı.
    pub thread: Option<Uuid>,
    server_id: Option<Uuid>,
    pub can_write: Signal<bool>,
    /// Buradaki izinlerim (dosya, tepki, @herkes, mesaj silme).
    permissions: Signal<Permissions>,
    pub replying: Signal<Option<Message>>,
    pub editing: Signal<Option<Uuid>>,
    pub deleting: Signal<Option<Message>>,
    /// Emoji seçici açıksa: kimin için ve ekranın neresinde.
    pub picker: Signal<Option<(PickerTarget, f64, f64)>>,
    pub lightbox: Signal<Option<Attachment>>,
    pub uploads: Signal<Vec<Upload>>,
    /// "Diğer işlemler" menüsü açıksa: hangi mesaj ve ekranın neresinde.
    pub menu: Signal<Option<(Message, f64, f64)>>,
    pub forwarding: Signal<Option<Message>>,
    /// Anket penceresi açık mı?
    pub polling: Signal<bool>,
    notice: Signal<Option<String>>,
    /// "Yeni mesajlar" çizgisinin hemen altındaki mesaj.
    divider: Signal<Option<Uuid>>,
    at_bottom: Signal<bool>,
}

impl Chat {
    pub fn spot(self) -> Spot {
        Spot { channel: self.id, thread: self.thread }
    }

    /// Bu sohbetin içindeki bir elemanın CSS seçicisi. Ekranda kanal ve dizi birlikte
    /// durabildiği için aramalar her zaman bununla sınırlanır.
    pub fn selector(self, inner: &str) -> String {
        format!("#chat-{} {inner}", self.spot().key())
    }

    pub fn focus_composer(self) {
        document::eval(&format!("document.querySelector('{}')?.focus()", self.selector(".composer textarea")));
    }

    /// Buradaki kişiler (kendim dahil olmayabilir).
    pub fn people(self, store: Store) -> Vec<PublicUser> {
        match self.server_id {
            Some(id) => store.members.read().get(&id).map(|l| l.iter().map(|m| m.user.clone()).collect()).unwrap_or_default(),
            None => store.conversations.read().iter().find(|c| c.id == self.id).map(|c| c.members.clone()).unwrap_or_default(),
        }
    }

    pub fn can(self, p: Perm) -> bool {
        self.permissions.read().has(p)
    }

    /// Burada anılabilecek roller.
    pub fn roles(self, store: Store) -> Vec<Role> {
        let Some(id) = self.server_id.filter(|_| self.can(Perm::MentionEveryone)) else { return vec![] };
        store.details.read().get(&id).map(|d| d.roles.iter().filter(|r| !r.is_default()).cloned().collect()).unwrap_or_default()
    }

    /// Yazma kutusunun üstünde kısa bir uyarı gösterir.
    pub fn notify(mut self, text: impl Into<String>) {
        self.notice.set(Some(text.into()));
    }

    pub fn react(self, store: Store, channel_id: Uuid, message_id: Uuid, emoji: String, on: bool) {
        spawn(async move {
            match api::react(message_id, &emoji, on).await {
                Ok(reactions) => store.apply(Event::ReactionsUpdated { channel_id, message_id, reactions }),
                Err(e) => self.notify(e.message),
            }
        });
    }

    /// Sabitleme: kanalda yetkililer, DM'de herkes.
    pub fn can_pin(self) -> bool {
        self.server_id.is_none() || self.can(Perm::ManageMessages)
    }

    /// Mesaja kaydırır ve kısa süre vurgular; yüklü değilse çevresini yükler.
    async fn show_message(self, store: Store, message_id: Uuid) {
        let js = format!(
            "await new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)));
             const m = document.querySelector('{}'); if (!m) return false;
             m.scrollIntoView({{ block: 'center' }}); m.classList.remove('flash'); void m.offsetWidth; m.classList.add('flash'); return true;",
            self.selector(&format!("[id=\"m-{message_id}\"]"))
        );
        if let Ok(false) = document::eval(&js).join::<bool>().await {
            if let Err(e) = store.load_around(self.spot(), message_id).await {
                return self.notify(e);
            }
            if let Ok(false) = document::eval(&js).join::<bool>().await {
                self.notify(ts!("Bu mesaj silinmiş.", "This message was deleted."));
            }
        }
    }

    fn scroll_to_bottom(self) {
        document::eval(&format!("const s = document.querySelector('{}'); if (s) s.scrollTop = 0", self.selector(".message-scroller")));
    }

    /// Mesaj gönderildi: çizgi kalkar, liste en alta iner.
    pub fn sent(mut self) {
        self.divider.set(None);
        self.notice.set(None);
        self.scroll_to_bottom();
    }
}

/// Sunucu kanalındaki sohbet.
#[component]
pub fn ChannelChat(channel: Channel, thread: Option<Uuid>) -> Element {
    let store = use_store();
    let permissions = store.channel_permissions(&channel);
    let standing = store.my_standing(channel.server_id).unwrap_or_default();
    let silenced = standing.is_silenced(Utc::now()) && !permissions.has(Perm::Administrator);
    let disabled = if channel.kind == ChannelKind::Voice {
        Some(ts!("Sesli kanallarda mesajlaşma yok.", "Voice channels have no text chat.").to_string())
    } else if silenced {
        Some(match standing.timeout_until {
            Some(t) if !standing.muted => t!("Zaman aşımındasın: {} tarihine kadar okuyabilir ama yazamazsın.", "You're timed out: you can read but not write until {}.",
                crate::components::local_time(t, "%d.%m.%Y %H:%M")
            ),
            _ => ts!("Susturuldun: mesajları okuyabilir ama yazamazsın.", "You're muted: you can read but not write.").to_string(),
        })
    } else if !shared::can_write(permissions, channel.kind) {
        Some(match channel.kind {
            ChannelKind::Announcement => ts!("Bu kanala sadece yetkililer yazabilir.", "Only authorized members can write here.").to_string(),
            _ => ts!("Bu kanala yazma iznin yok.", "You don't have permission to write here.").to_string(),
        })
    } else {
        None
    };
    if channel.kind == ChannelKind::Voice && thread.is_none() {
        return rsx! { super::rooms::VoiceStage { room: channel.id, server_id: Some(channel.server_id) } };
    }
    let mut intro_text = t!("Burası #{} kanalının başlangıcı.", "This is the beginning of #{}.", channel.name);
    if let Some(topic) = &channel.topic {
        intro_text.push('\n');
        intro_text.push_str(topic);
    }
    rsx! {
        ChatView { id: channel.id, thread, server_id: channel.server_id,
            intro_title: t!("#{0} kanalına hoş geldin!", "Welcome to #{0}!", channel.name),
            intro_text,
            placeholder: if thread.is_some() { ts!("Diziye yanıt yaz", "Reply in thread").to_string() } else { t!("#{0} kanalına mesaj gönder", "Message #{0}", channel.name) },
            disabled, permissions, show_author: true }
    }
}

/// Mesajlaşma alanı. `id` bir kanal ya da DM sohbeti olabilir.
/// `thread`: doluysa oradaki yanıt dizisi. `key` ile kullanılmalı; ikisi sonradan değişmez.
/// `disabled`: yazma kutusu yerine gösterilecek açıklama.
/// `show_author`: birden fazla kişinin yazdığı yerlerde doğru.
#[component]
pub fn ChatView(
    id: Uuid,
    thread: Option<Uuid>,
    server_id: Option<Uuid>,
    intro_title: String,
    intro_text: String,
    placeholder: String,
    disabled: Option<String>,
    permissions: Permissions,
    show_author: bool,
) -> Element {
    let store = use_store();
    let can_write = disabled.is_none();
    let mut chat = use_context_provider(|| Chat {
        id,
        thread,
        server_id,
        can_write: Signal::new(can_write),
        permissions: Signal::new(permissions),
        replying: Signal::new(None),
        editing: Signal::new(None),
        deleting: Signal::new(None),
        picker: Signal::new(None),
        lightbox: Signal::new(None),
        uploads: Signal::new(vec![]),
        menu: Signal::new(None),
        forwarding: Signal::new(None),
        polling: Signal::new(false),
        notice: Signal::new(None),
        divider: Signal::new(None),
        at_bottom: Signal::new(true),
    });
    use_effect(use_reactive!(|can_write, permissions| {
        chat.can_write.set(can_write);
        chat.permissions.set(permissions);
    }));
    use_mark_read(chat);
    use_read_receipts(id, server_id);
    let spot = chat.spot();
    let key = spot.key();
    // Yanıt alıntısı, arama ya da sabitlenenlerden gelen "şu mesaja git".
    let mut jump = store.jump;
    use_effect(move || {
        if let Some((_, target)) = jump().filter(|(place, _)| *place == key) {
            if store.messages.read().contains_key(&key) {
                jump.set(None);
                spawn(chat.show_message(store, target));
            }
        }
    });

    // Sürüklenen dosyalar. Sayfanın içinden başlayan sürüklemeler (metin, bağlantı) sayılmaz.
    let mut dragging = use_signal(|| false);
    let mut own_drag = use_signal(|| false);

    // Önbellekte yoksa yükle (ilk açılışta ve bağlantı yeniden kurulunca).
    use_effect(move || {
        if !store.messages.read().contains_key(&key) {
            store.ensure_messages(spot);
        }
    });

    let entry = store.messages.read().get(&key).cloned();
    let has_newer = entry.as_ref().is_some_and(|e| e.has_newer);
    let pending = store.pending.read().get(&key).cloned().unwrap_or_default();

    rsx! {
        div { class: "chat", id: "chat-{key}",
            ondragstart: move |_| own_drag.set(true),
            ondragend: move |_| own_drag.set(false),
            ondragenter: move |e| { e.prevent_default(); if can_write && chat.can(Perm::AttachFiles) && !own_drag() { dragging.set(true) } },
            ondragover: move |e| e.prevent_default(),
            ondrop: move |e| e.prevent_default(),
            match entry {
                None => rsx! { div { class: "pane-message muted", {ts!("Mesajlar yükleniyor...", "Loading messages...")} } },
                Some(entry) => rsx! {
                    MessageList { intro_title, intro_text, items: entry.items, pending, show_author,
                        has_more: entry.has_more, loading_older: entry.loading_older, has_newer: entry.has_newer }
                },
            }
            if !*chat.at_bottom.read() || has_newer {
                button { class: "jump-latest", onclick: move |_| if has_newer { store.show_latest(spot) } else { chat.scroll_to_bottom() },
                    match store.unread_in(key).0 {
                        0 => ts!("En yeni mesajlara git", "Jump to latest").to_string(),
                        n => t!("{n} yeni mesaj", "{n} new messages"),
                    }
                    Icon { glyph: Glyph::Chevron, size: 16 }
                }
            }
            if let Some(text) = chat.notice.read().clone() {
                div { class: "chat-notice", role: "status",
                    span { "{text}" }
                    button { class: "icon-button", title: ts!("Kapat", "Close"), onclick: move |_| chat.notice.set(None), Icon { glyph: Glyph::Close, size: 16 } }
                }
            }
            TypingLine {}
            match disabled {
                Some(reason) => rsx! { div { class: "composer-disabled muted", "{reason}" } },
                None => rsx! { Composer { placeholder } },
            }
            if dragging() {
                div { class: "drop-zone",
                    ondragleave: move |_| dragging.set(false),
                    ondrop: move |e| { e.prevent_default(); dragging.set(false); chat.add_files(e.data_transfer().files()) },
                    div { Icon { glyph: Glyph::Clip, size: 40 } strong { {ts!("Eklemek için bırak", "Drop to attach")} } span { {ts!("Dosya başına en fazla 25 MB", "Up to 25 MB per file")} } }
                }
            }
        }
        if let Some((PickerTarget::Message(message_id), x, y)) = *chat.picker.read() {
            EmojiPicker { x, y, on_close: move |_| chat.picker.set(None),
                on_pick: move |emoji| { chat.picker.set(None); chat.react(store, id, message_id, emoji, true) } }
        }
        if let Some((message, x, y)) = chat.menu.read().clone() {
            MessageMenu { key: "{message.id}", message, x, y }
        }
        if let Some(message) = chat.forwarding.read().clone() {
            ForwardModal { key: "{message.id}", message, on_close: move |_| chat.forwarding.set(None) }
        }
        if *chat.polling.read() { PollModal { on_close: move |_| chat.polling.set(false) } }
        if let Some(message) = chat.deleting.read().clone() {
            DeleteModal { key: "{message.id}", message, on_close: move |_| chat.deleting.set(None) }
        }
        if let Some(a) = chat.lightbox.read().clone() {
            div { class: "lightbox", role: "dialog", aria_label: "{a.name}", tabindex: "-1",
                onmounted: move |e| async move { let _ = e.set_focus(true).await; },
                onkeydown: move |e| if e.key() == Key::Escape { chat.lightbox.set(None) },
                onclick: move |_| chat.lightbox.set(None),
                img { src: api::file_url(a.id), alt: "{a.name}", onclick: move |e| e.stop_propagation() }
                footer { onclick: move |e| e.stop_propagation(),
                    span { class: "ellipsis", "{a.name}" }
                    a { href: api::file_url(a.id), target: "_blank", rel: "noopener", {ts!("Yeni sekmede aç", "Open in a new tab")} }
                    button { class: "icon-button", title: ts!("Kapat (Esc)", "Close (Esc)"), onclick: move |_| chat.lightbox.set(None), Icon { glyph: Glyph::Close } }
                }
            }
        }
    }
}

/// Okundu bilgisi açıksa, sohbettekilerin nereye kadar okuduğunu yükler.
fn use_read_receipts(id: Uuid, server_id: Option<Uuid>) {
    let store = use_store();
    let session = use_session();
    let on = use_memo(move || session.read().me().is_some_and(|m| m.settings.send_read_receipts));
    use_effect(move || {
        // `unread_loaded`: bağlantı yeniden kurulunca tekrar yüklensin.
        match (on(), store.unread_loaded() && server_id.is_none()) {
            (true, true) => {
                spawn(store.load_reads(id));
            }
            (false, _) => store.forget_reads(),
            _ => {}
        }
    });
}

/// "Bora yazıyor..."
#[component]
fn TypingLine() -> Element {
    let store = use_store();
    let chat = use_context::<Chat>();
    let ids = store.typing_in(chat.spot());
    let people = chat.people(store);
    let names: Vec<String> = ids.iter().filter_map(|id| people.iter().find(|p| p.id == *id)).map(|p| p.name().to_string()).collect();
    let text = match &names[..] {
        [] => String::new(),
        [a] => t!("{a} yazıyor...", "{a} is typing..."),
        [a, b] => t!("{a} ve {b} yazıyor...", "{a} and {b} are typing..."),
        _ => t!("Birkaç kişi yazıyor...", "Several people are typing..."),
    };
    // Boşken de yer tutar; mesajlar yukarı aşağı oynamaz.
    rsx! { div { class: "typing-line muted ellipsis", role: "status", "{text}" } }
}

/// Ekranda görünen mesajları okunmuş sayar ve "Yeni mesajlar" çizgisini yerleştirir.
/// Sekme arkadayken ya da yukarı kaydırılmışken gelenler okunmamış kalır.
fn use_mark_read(mut chat: Chat) {
    let store = use_store();
    let mut viewing = store.viewing;
    let spot = chat.spot();
    let key = spot.key();
    // Çizgi, ekrana ilk bakışta konur; bakarken gelen mesajlar çizgiyi oynatmaz.
    let mut settled = use_signal(|| false);
    use_effect(move || {
        let watching = *store.visible.read() && *chat.at_bottom.read();
        let loaded = store.messages.read().get(&key).is_some_and(|e| !e.has_newer) && store.unread_loaded();
        let unread = store.unread.read().get(&key).cloned();
        if !watching || !loaded {
            if !watching {
                settled.set(false);
            }
            if viewing.peek().contains(&key) {
                viewing.write().remove(&key);
            }
            return;
        }
        if !viewing.peek().contains(&key) {
            viewing.write().insert(key);
        }
        if let Some(u) = unread {
            if !*settled.peek() {
                chat.divider.set(Some(u.first_id));
            }
            store.mark_read(spot, u.last_id);
        }
        settled.set(true);
    });
    use_drop(move || {
        if viewing.peek().contains(&key) {
            viewing.write().remove(&key);
        }
    });
}

#[component]
fn DeleteModal(message: Message, on_close: EventHandler<()>) -> Element {
    let store = use_store();
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let (channel_id, message_id, has_thread) = (message.channel_id, message.id, message.thread.is_some());
    let stub = message.clone().into_deleted();
    rsx! {
        Modal { title: ts!("Mesajı sil", "Delete message"), on_close,
            div { class: "stack",
                p { {ts!("Bu mesaj herkesten silinecek. Geri alınamaz.", "This message will be deleted for everyone. This can't be undone.")} }
                blockquote { class: "delete-preview", strong { "{message.author.name()}" } p { "{message.summary()}" } }
                crate::components::ErrorBox { message: error() }
                div { class: "row",
                    button { class: "danger", disabled: busy(), autofocus: true,
                        onclick: move |_| { let stub = stub.clone(); async move {
                            busy.set(true);
                            match api::delete_message(message_id).await {
                                Ok(()) => {
                                    // Altında dizi varsa yeri "silinmiş mesaj" olarak durur.
                                    store.apply(if has_thread { Event::MessageUpdated(stub.clone()) } else { Event::MessageDeleted { channel_id, message_id } });
                                    on_close.call(())
                                }
                                Err(e) => { error.set(Some(e.message)); busy.set(false) }
                            }
                        } },
                        {ts!("Sil", "Delete")}
                    }
                    button { onclick: move |_| on_close.call(()), {ts!("Vazgeç", "Cancel")} }
                }
            }
        }
    }
}

#[component]
fn MessageList(
    intro_title: String,
    intro_text: String,
    items: Vec<Message>,
    pending: Vec<PendingMessage>,
    show_author: bool,
    has_more: bool,
    loading_older: bool,
    has_newer: bool,
) -> Element {
    let store = use_store();
    let session = use_session();
    let me = session.read().me().cloned();
    let chat = use_context::<Chat>();
    let spot = chat.spot();
    let (mut at_bottom, divider) = (chat.at_bottom, chat.divider);

    rsx! {
        // column-reverse: tarayıcı kaydırmayı en altta tutar; yeni mesaj gelince
        // kendiliğinden aşağıda kalır, yukarıdayken de sayfa zıplamaz.
        div { class: "message-scroller",
            onmounted: move |_| at_bottom.set(true),
            onscroll: move |e| {
                // column-reverse'te en üst = -(scrollHeight - clientHeight)
                let top = e.data().scroll_top();
                let bottom = top > -120.0;
                if *at_bottom.peek() != bottom { at_bottom.set(bottom) }
                let max = (e.data().scroll_height() - e.data().client_height()) as f64;
                if max + top < 200.0 {
                    store.load_older(spot);
                }
            },
            // Ekran okuyucular yeni gelen mesajı okur.
            div { class: "message-list", role: "log", aria_live: "polite", aria_relevant: "additions", aria_label: ts!("Mesajlar", "Messages"),
                if has_more {
                    div { class: "history-start muted",
                        if loading_older { {ts!("Eski mesajlar yükleniyor...", "Loading older messages...")} } else {
                            button { onclick: move |_| store.load_older(spot), {ts!("Daha eski mesajları yükle", "Load older messages")} }
                        }
                    }
                } else if spot.thread.is_none() {
                    div { class: "channel-intro",
                        h2 { "{intro_title}" }
                        p { class: "muted pre-wrap", "{intro_text}" }
                    }
                }
                for (i, m) in items.iter().enumerate() {
                    {
                        let prev = i.checked_sub(1).map(|p| &items[p]);
                        let new_day = prev.is_none_or(|p| local_date(p.created_at) != local_date(m.created_at));
                        let first_new = *divider.read() == Some(m.id);
                        let grouped = !new_day && spot.thread != prev.map(|p| p.id) && !first_new && m.reply.is_none() && prev.is_some_and(|p| {
                            p.author.id == m.author.id
                                && m.created_at - p.created_at < Duration::minutes(GROUP_WINDOW_MINUTES)
                        });
                        let mine = me.as_ref().is_some_and(|me| me.id == m.author.id);
                        let day = new_day.then(|| day_label(m.created_at));
                        let thread_start = spot.thread == Some(m.id);
                        rsx! {
                            MessageItem { key: "{m.id}", message: m.clone(), grouped, mine, show_author, day, first_new, thread_start }
                        }
                    }
                }
                if has_newer {
                    div { class: "history-start muted",
                        button { onclick: move |_| async move {
                                // Bakılan mesaj yerinde kalsın.
                                let eval = document::eval(&format!(
                                    "const s = document.querySelector('{}'), m = [...s.querySelectorAll('article.message')].pop();
                                     const y = m.getBoundingClientRect().top; await dioxus.recv();
                                     await new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)));
                                     s.scrollTop += m.getBoundingClientRect().top - y;",
                                    chat.selector(".message-scroller")
                                ));
                                store.load_newer(spot).await;
                                let _ = eval.send(true);
                                let _ = eval.join::<()>().await;
                            },
                            {ts!("Daha yeni mesajları yükle", "Load newer messages")} }
                    }
                }
                for p in pending {
                    {
                        let nonce = p.nonce;
                        let name = me.as_ref().map(|m| m.name().to_string()).unwrap_or_default();
                        rsx! {
                            div { key: "{nonce}", class: if p.error.is_some() { "message pending failed" } else { "message pending" },
                                div { class: "message-gutter" }
                                div { class: "message-body",
                                    if !p.request.content.is_empty() {
                                        div { class: "message-content", Markdown { content: p.request.content.clone(), people: vec![], me: None } }
                                    }
                                    if let Some(id) = p.request.sticker.clone() { crate::components::StickerImage { id, size: 96 } }
                                    for f in &p.files { div { key: "{f.id}", class: "muted", "📎 {f.name}" } }
                                    if let Some(error) = &p.error {
                                        div { class: "message-failed",
                                            span { "{error}" }
                                            button { class: "link-button", onclick: move |_| store.retry_message(spot, nonce), {ts!("Tekrar dene", "Try again")} }
                                            button { class: "link-button", onclick: move |_| store.discard_message(spot, nonce), {ts!("Sil", "Delete")} }
                                        }
                                    } else {
                                        small { class: "muted", {t!("Gönderiliyor... ({name})", "Sending... ({name})")} }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// `day`: bu mesajdan önce gösterilecek gün ayracı ("Bugün", "12 Aralık 2026").
#[component]
fn MessageItem(message: Message, grouped: bool, mine: bool, show_author: bool, day: Option<String>, first_new: bool, thread_start: bool) -> Element {
    let count = message.thread.as_ref().map_or(0, |t| t.count);
    rsx! {
        if let Some(day) = day {
            div { class: "day-separator", span { "{day}" } }
        }
        if first_new {
            div { class: "day-separator new-separator", span { {ts!("Yeni mesajlar", "New messages")} } }
        }
        MessageRow { message, grouped, mine, show_author }
        // Dizide ilk mesajı yanıtlardan ayırır.
        if thread_start {
            div { class: "day-separator thread-separator", span { if count == 0 { {ts!("Henüz yanıt yok", "No replies yet")} } else { {super::message_parts::reply_count(count)} } } }
        }
    }
}

fn local_date(t: DateTime<Utc>) -> chrono::NaiveDate {
    t.with_timezone(&Local).date_naive()
}

fn day_label(t: DateTime<Utc>) -> String {
    let day = local_date(t);
    let today = Local::now().date_naive();
    if day == today {
        ts!("Bugün", "Today").into()
    } else if Some(day) == today.pred_opt() {
        ts!("Dün", "Yesterday").into()
    } else {
        if shared::i18n::is_english() {
            return day.format("%-d %B %Y").to_string();
        }
        const MONTHS: [&str; 12] = ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"];
        use chrono::Datelike;
        format!("{} {} {}", day.day(), MONTHS[day.month0() as usize], day.year())
    }
}
