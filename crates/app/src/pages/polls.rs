//! Anketler: oluşturma penceresi ve mesajın içindeki oy düğmeleri.

use shared::t;
use shared::ts;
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

fn durations() -> [(&'static str, &'static str); 5] {
    [("", ts!("Süresiz", "No time limit")), ("1", ts!("1 saat", "1 hour")), ("24", ts!("1 gün", "1 day")), ("72", ts!("3 gün", "3 days")), ("168", ts!("1 hafta", "1 week"))]
}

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
        let req = SendMessage { content: question(), nonce: None, reply_to: None, thread: chat.thread, attachments: vec![], poll: Some(poll), sticker: None };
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
        Modal { title: ts!("Anket oluştur", "Create poll"), on_close,
            form { class: "stack", onsubmit: submit,
                label { {ts!("Soru", "Question")}
                    input { value: "{question}", autofocus: true, maxlength: "{POLL_QUESTION_MAX}", placeholder: ts!("ör. Toplantı hangi gün olsun?", "e.g. Which day should we meet?"),
                        oninput: move |e| question.set(e.value()) }
                }
                fieldset { class: "poll-options",
                    legend { {ts!("Seçenekler", "Options")} }
                    for (i, o) in options().into_iter().enumerate() {
                        div { key: "{i}", class: "row",
                            input { value: "{o}", maxlength: "{POLL_OPTION_MAX}", placeholder: t!("{0}. seçenek", "Option {0}", i + 1), aria_label: t!("{0}. seçenek", "Option {0}", i + 1),
                                oninput: move |e| options.write()[i] = e.value() }
                            if options.read().len() > *POLL_OPTIONS.start() {
                                button { class: "icon-button", r#type: "button", title: ts!("Seçeneği çıkar", "Remove option"), onclick: move |_| { options.write().remove(i); },
                                    Icon { glyph: Glyph::Close, size: 16 } }
                            }
                        }
                    }
                    if options.read().len() < *POLL_OPTIONS.end() {
                        button { r#type: "button", onclick: move |_| options.write().push(String::new()), Icon { glyph: Glyph::Plus, size: 16 } {ts!("Seçenek ekle", "Add option")} }
                    }
                }
                label { {ts!("Süre", "Duration")}
                    select { value: "{hours}", onchange: move |e| hours.set(e.value()),
                        for (v, label) in durations() { option { key: "{v}", value: v, "{label}" } }
                    }
                }
                label { class: "toggle",
                    input { r#type: "checkbox", checked: multiple(), onchange: move |e| multiple.set(e.checked()) }
                    {ts!("Birden fazla seçenek işaretlenebilsin", "Allow multiple choices")}
                }
                ErrorBox { message: error() }
                button { class: "primary", r#type: "submit", disabled: busy() || question.read().trim().is_empty() || filled < *POLL_OPTIONS.start(), {ts!("Gönder", "Send")} }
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
    let name = |id: &Uuid| if *id == me { ts!("Sen", "You").to_string() } else { people.iter().find(|p| p.id == *id).map_or(ts!("Eski üye", "Former member").into(), |p| p.name().to_string()) };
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
        _ if closed => ts!("Kapandı", "Closed").to_string(),
        Some(t) => t!("{} tarihinde kapanır", "Closes on {}", local_time(t, "%d.%m %H:%M")),
        None if multiple => ts!("Birden fazla seçebilirsin", "You can pick more than one").into(),
        None => ts!("Bir seçenek seç", "Pick an option").into(),
    };
    rsx! {
        div { class: "poll", role: "group", aria_label: ts!("Anket", "Poll"),
            for (i, o) in (0..).zip(poll.options.iter()) {
                {
                    let chosen = mine.contains(&i);
                    let percent = (o.votes.len() * 100).checked_div(voters).unwrap_or(0);
                    let who = o.votes.iter().map(name).collect::<Vec<_>>().join(", ");
                    let mine = mine.clone();
                    rsx! {
                        button { key: "{i}", class: if chosen { "poll-option mine" } else { "poll-option" }, aria_pressed: chosen, disabled: closed,
                            title: if who.is_empty() { ts!("Henüz oy yok", "No votes yet").to_string() } else { who },
                            style: "--percent: {percent}%;", onclick: move |_| vote(i, mine.clone()),
                            span { class: "poll-text", if chosen { Icon { glyph: Glyph::Check, size: 16 } } "{o.text}" }
                            span { class: "poll-count", "{o.votes.len()} · %{percent}" }
                        }
                    }
                }
            }
            small { class: "muted", {t!("{voters} kişi oy verdi · {state}", "{voters} voted · {state}")} }
        }
    }
}
