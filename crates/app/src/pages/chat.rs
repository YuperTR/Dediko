//! Mesaj listesi ve mesaj yazma kutusu. Tek tek mesajları (balon, düz satır)
//! seçili düzen çizer (`layouts::MessageRow`).

use chrono::{DateTime, Duration, Local, Utc};
use dioxus::prelude::*;
use shared::{Channel, ChannelKind, Message};
use uuid::Uuid;

use crate::{
    components::{Glyph, Icon},
    layouts::MessageRow,
    session::use_session,
    store::{PendingMessage, use_store},
};

/// Aynı kişinin bu kadar süre içindeki ardışık mesajları tek grupta gösterilir.
const GROUP_WINDOW_MINUTES: i64 = 7;

/// Sunucu kanalındaki sohbet.
#[component]
pub fn ChannelChat(channel: Channel, can_write: bool) -> Element {
    let disabled = if channel.kind == ChannelKind::Voice {
        Some("Sesli kanallarda mesajlaşma yok. Sesli görüşme ilerleyen günlerde eklenecek.".to_string())
    } else if !can_write {
        Some("Bu kanala sadece yetkililer yazabilir.".to_string())
    } else {
        None
    };
    let mut intro_text = format!("Burası #{} kanalının başlangıcı.", channel.name);
    if let Some(topic) = &channel.topic {
        intro_text.push('\n');
        intro_text.push_str(topic);
    }
    rsx! {
        ChatView { id: channel.id,
            intro_title: "#{channel.name} kanalına hoş geldin!",
            intro_text,
            placeholder: "#{channel.name} kanalına mesaj gönder",
            disabled, show_author: true }
    }
}

/// Mesajlaşma alanı. `id` bir kanal ya da DM sohbeti olabilir.
/// `disabled`: yazma kutusu yerine gösterilecek açıklama.
/// `show_author`: birden fazla kişinin yazdığı yerlerde doğru.
#[component]
pub fn ChatView(
    id: Uuid,
    intro_title: String,
    intro_text: String,
    placeholder: String,
    disabled: Option<String>,
    show_author: bool,
) -> Element {
    let store = use_store();
    // Önbellekte yoksa yükle (ilk açılışta ve bağlantı yeniden kurulunca).
    use_effect(use_reactive!(|id| {
        if !store.messages.read().contains_key(&id) {
            store.ensure_messages(id);
        }
    }));

    let entry = store.messages.read().get(&id).cloned();
    let pending = store.pending.read().get(&id).cloned().unwrap_or_default();

    rsx! {
        div { class: "chat",
            match entry {
                None => rsx! { div { class: "pane-message muted", "Mesajlar yükleniyor..." } },
                Some(entry) => rsx! {
                    MessageList { channel_id: id, intro_title, intro_text, items: entry.items, pending, show_author,
                        has_more: entry.has_more, loading_older: entry.loading_older }
                },
            }
            match disabled {
                Some(reason) => rsx! { div { class: "composer-disabled muted", "{reason}" } },
                None => rsx! { Composer { channel_id: id, placeholder } },
            }
        }
    }
}

#[component]
fn MessageList(
    channel_id: Uuid,
    intro_title: String,
    intro_text: String,
    items: Vec<Message>,
    pending: Vec<PendingMessage>,
    show_author: bool,
    has_more: bool,
    loading_older: bool,
) -> Element {
    let store = use_store();
    let session = use_session();
    let me = session.read().me().cloned();

    rsx! {
        // column-reverse: tarayıcı kaydırmayı en altta tutar; yeni mesaj gelince
        // kendiliğinden aşağıda kalır, yukarıdayken de sayfa zıplamaz.
        div { class: "message-scroller",
            onscroll: move |e| {
                // column-reverse'te en üst = -(scrollHeight - clientHeight)
                let top = e.data().scroll_top();
                let max = (e.data().scroll_height() - e.data().client_height()) as f64;
                if max + top < 200.0 {
                    store.load_older(channel_id);
                }
            },
            div { class: "message-list",
                if has_more {
                    div { class: "history-start muted",
                        if loading_older { "Eski mesajlar yükleniyor..." } else {
                            button { onclick: move |_| store.load_older(channel_id), "Daha eski mesajları yükle" }
                        }
                    }
                } else {
                    div { class: "channel-intro",
                        h2 { "{intro_title}" }
                        p { class: "muted pre-wrap", "{intro_text}" }
                    }
                }
                for (i, m) in items.iter().enumerate() {
                    {
                        let prev = i.checked_sub(1).map(|p| &items[p]);
                        let new_day = prev.is_none_or(|p| local_date(p.created_at) != local_date(m.created_at));
                        let grouped = !new_day && prev.is_some_and(|p| {
                            p.author.id == m.author.id
                                && m.created_at - p.created_at < Duration::minutes(GROUP_WINDOW_MINUTES)
                        });
                        let mine = me.as_ref().is_some_and(|me| me.id == m.author.id);
                        let day = new_day.then(|| day_label(m.created_at));
                        rsx! { MessageItem { key: "{m.id}", message: m.clone(), grouped, mine, show_author, day } }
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
                                    div { class: "message-content", "{p.content}" }
                                    if let Some(error) = &p.error {
                                        div { class: "message-failed",
                                            span { "{error}" }
                                            button { class: "link-button", onclick: move |_| store.retry_message(channel_id, nonce), "Tekrar dene" }
                                            button { class: "link-button", onclick: move |_| store.discard_message(channel_id, nonce), "Sil" }
                                        }
                                    } else {
                                        small { class: "muted", "Gönderiliyor... ({name})" }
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
fn MessageItem(message: Message, grouped: bool, mine: bool, show_author: bool, day: Option<String>) -> Element {
    rsx! {
        if let Some(day) = day {
            div { class: "day-separator", span { "{day}" } }
        }
        MessageRow { message, grouped, mine, show_author }
    }
}

#[component]
fn Composer(channel_id: Uuid, placeholder: String) -> Element {
    let store = use_store();
    let mut text = use_signal(String::new);

    let mut send = move || {
        let content = text();
        if shared::clean_message(&content).is_ok() {
            store.send_message(channel_id, content);
            text.set(String::new());
        }
    };

    // Satır sayısına göre büyüyen yazma kutusu (en fazla 10 satır).
    let rows = text().lines().count().clamp(1, 10);
    let over = text().chars().count() > shared::MESSAGE_MAX;

    rsx! {
        form { class: "composer",
            onsubmit: move |e: FormEvent| { e.prevent_default(); send() },
            textarea {
                value: "{text}", rows: "{rows}", autofocus: true,
                placeholder: "{placeholder}",
                oninput: move |e| text.set(e.value()),
                // Enter gönderir, Shift+Enter yeni satır.
                onkeydown: move |e: KeyboardEvent| {
                    if e.key() == Key::Enter && !e.modifiers().shift() {
                        e.prevent_default();
                        send();
                    }
                },
            }
            button { class: "primary send-button", r#type: "submit", title: "Gönder", disabled: over || text().trim().is_empty(),
                // Odak yazma kutusunda kalsın.
                onmousedown: move |e| e.prevent_default(),
                Icon { glyph: Glyph::Send }
            }
            small { class: "muted composer-hint", "Enter ile gönder, Shift+Enter ile yeni satır" }
            if over { small { class: "err", "{text().chars().count()} / {shared::MESSAGE_MAX}" } }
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
        "Bugün".into()
    } else if Some(day) == today.pred_opt() {
        "Dün".into()
    } else {
        const MONTHS: [&str; 12] = ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"];
        use chrono::Datelike;
        format!("{} {} {}", day.day(), MONTHS[day.month0() as usize], day.year())
    }
}
