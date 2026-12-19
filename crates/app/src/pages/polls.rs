//! Anketler: oluşturma penceresi ve mesajın içindeki oy düğmeleri.

use chrono::Utc;
use dioxus::prelude::*;
use shared::{CreatePoll, Message, POLL_OPTION_MAX, POLL_OPTIONS, POLL_QUESTION_MAX, SendMessage};
use uuid::Uuid;

use super::chat::Chat;
use crate::{
    api,
    components::{ErrorBox, Glyph, Icon, Modal, local_time},
    session::use_session,
    store::{Event, use_store},
};

const DURATIONS: [(&str, &str); 5] = [("", "Süresiz"), ("1", "1 saat"), ("24", "1 gün"), ("72", "3 gün"), ("168", "1 hafta")];

#[component]
pub fn PollModal(on_close: EventHandler<()>) -> Element {
    let store = use_store();
    let chat = use_context::<Chat>();
    let mut question = use_signal(String::new);
    let mut options = use_signal(|| vec![String::new(); 2]);
    let mut multiple = use_signal(|| false);
    let mut hours = use_signal(String::new);
    let mut error = use_signal(|| None::<String>);
    let mut busy = use_signal(|| false);
    let filled = options.read().iter().filter(|o| !o.trim().is_empty()).count();

    let submit = move |e: FormEvent| async move {
        e.prevent_default();
        if busy() {
            return;
        }
        busy.set(true);
        let poll = CreatePoll { options: options(), multiple: multiple(), hours: hours().parse().ok() };
        let req = SendMessage { content: question(), nonce: None, reply_to: None, attachments: vec![], poll: Some(poll) };
        match api::send_message(chat.id, &req).await {
            Ok(m) => {
                store.apply(Event::MessageCreated(m));
                chat.sent();
                on_close.call(());
            }
            Err(e) => {
                error.set(Some(e.message));
                busy.set(false);
            }
        }
    };

    rsx! {
        Modal { title: "Anket oluştur", on_close,
            form { class: "stack", onsubmit: submit,
                label { "Soru"
                    input { value: "{question}", autofocus: true, maxlength: "{POLL_QUESTION_MAX}", placeholder: "ör. Toplantı hangi gün olsun?",
                        oninput: move |e| question.set(e.value()) }
                }
                fieldset { class: "poll-options",
                    legend { "Seçenekler" }
                    for (i, o) in options().into_iter().enumerate() {
                        div { key: "{i}", class: "row",
                            input { value: "{o}", maxlength: "{POLL_OPTION_MAX}", placeholder: "{i + 1}. seçenek", aria_label: "{i + 1}. seçenek",
                                oninput: move |e| options.write()[i] = e.value() }
                            if options.read().len() > *POLL_OPTIONS.start() {
                                button { class: "icon-button", r#type: "button", title: "Seçeneği çıkar", onclick: move |_| { options.write().remove(i); },
                                    Icon { glyph: Glyph::Close, size: 16 } }
                            }
                        }
                    }
                    if options.read().len() < *POLL_OPTIONS.end() {
                        button { r#type: "button", onclick: move |_| options.write().push(String::new()), Icon { glyph: Glyph::Plus, size: 16 } "Seçenek ekle" }
                    }
                }
                label { "Süre"
                    select { value: "{hours}", onchange: move |e| hours.set(e.value()),
                        for (v, label) in DURATIONS { option { key: "{v}", value: v, "{label}" } }
                    }
                }
                label { class: "toggle",
                    input { r#type: "checkbox", checked: multiple(), onchange: move |e| multiple.set(e.checked()) }
                    "Birden fazla seçenek işaretlenebilsin"
                }
                ErrorBox { message: error() }
                button { class: "primary", r#type: "submit", disabled: busy() || question.read().trim().is_empty() || filled < *POLL_OPTIONS.start(), "Gönder" }
            }
        }
    }
}

/// Mesajdaki anket. Seçeneğe tıklamak oy verir, bir daha tıklamak geri alır.
#[component]
pub fn PollView(message: Message) -> Element {
    let store = use_store();
    let session = use_session();
    let chat = use_context::<Chat>();
    let (Some(poll), Some(me)) = (message.poll.clone(), session.read().me().map(|m| m.id)) else { return rsx! {} };
    let closed = poll.is_closed(Utc::now());
    let voters = poll.voters();
    let mine: Vec<i32> = (0..).zip(&poll.options).filter(|(_, o)| o.votes.contains(&me)).map(|(i, _)| i).collect();
    let people = chat.people(store);
    let name = |id: &Uuid| if *id == me { "Sen".to_string() } else { people.iter().find(|p| p.id == *id).map_or("Eski üye".into(), |p| p.name().to_string()) };
    let (id, channel_id, multiple) = (message.id, message.channel_id, poll.multiple);

    let vote = move |i: i32, mine: Vec<i32>| {
        let on = !mine.contains(&i);
        let mut options: Vec<i32> = if multiple { mine.into_iter().filter(|o| *o != i).collect() } else { vec![] };
        if on {
            options.push(i);
        }
        spawn(async move {
            match api::vote(id, options).await {
                Ok(poll) => store.apply(Event::PollUpdated { channel_id, message_id: id, poll }),
                Err(e) => chat.notify(e.message),
            }
        });
    };
    let state = match poll.closes_at {
        _ if closed => "Kapandı".to_string(),
        Some(t) => format!("{} tarihinde kapanır", local_time(t, "%d.%m %H:%M")),
        None if multiple => "Birden fazla seçebilirsin".into(),
        None => "Bir seçenek seç".into(),
    };
    rsx! {
        div { class: "poll", role: "group", aria_label: "Anket",
            for (i, o) in (0..).zip(poll.options.iter()) {
                {
                    let chosen = mine.contains(&i);
                    let percent = (o.votes.len() * 100).checked_div(voters).unwrap_or(0);
                    let who = o.votes.iter().map(name).collect::<Vec<_>>().join(", ");
                    let mine = mine.clone();
                    rsx! {
                        button { key: "{i}", class: if chosen { "poll-option mine" } else { "poll-option" }, aria_pressed: chosen, disabled: closed,
                            title: if who.is_empty() { "Henüz oy yok".to_string() } else { who },
                            style: "--percent: {percent}%;", onclick: move |_| vote(i, mine.clone()),
                            span { class: "poll-text", if chosen { Icon { glyph: Glyph::Check, size: 16 } } "{o.text}" }
                            span { class: "poll-count", "{o.votes.len()} · %{percent}" }
                        }
                    }
                }
            }
            small { class: "muted", "{voters} kişi oy verdi · {state}" }
        }
    }
}
