//! Düz mesaj satırı: solda avatar, yanında ad, saat ve metin.
//! Sunucu ve Çalışma alanı düzenleri kullanır; farkları CSS'te.

use dioxus::prelude::*;
use shared::Message;

use crate::{
    components::{Avatar, local_time},
    pages::{SeenLine, MessageActions, MessageContent, Reactions, ReplyQuote, ThreadLink},
    session::use_session,
    store::use_store,
};

#[component]
pub fn FlatMessage(message: Message, grouped: bool, mine: bool) -> Element {
    let time = local_time(message.created_at, "%H:%M");
    let full_time = local_time(message.created_at, "%d.%m.%Y %H:%M");
    let name = message.author.name().to_string();
    let role = use_store().role_style(message.server_id, message.author.id);
    let session = use_session();
    let mentioned = session.read().me().is_some_and(|me| message.mentions(me.id));
    let class = super::message_class(&[(grouped, "grouped"), (mine, "mine"), (mentioned, "mentioned")]);
    rsx! {
        article { class, id: "m-{message.id}",
            if let Some(reply) = message.reply.clone() { ReplyQuote { reply } }
            div { class: "message-gutter",
                if grouped {
                    span { class: "hover-time muted", title: "{full_time}", "{time}" }
                } else {
                    Avatar { name: name.clone(), url: message.author.avatar_url.clone(), size: 40 }
                }
            }
            div { class: "message-body",
                if !grouped {
                    header { class: "message-header",
                        span { class: if role.is_some() { "message-author role-color" } else { "message-author" }, style: role, "{name}" }
                        time { class: "muted", title: "{full_time}", "{time}" }
                    }
                }
                MessageContent { message: message.clone() }
                Reactions { message: message.clone() }
                ThreadLink { message: message.clone() }
                // Okundu bilgisi dizilerde tutulmaz.
                if mine && message.thread_id.is_none() { SeenLine { channel: message.channel_id, message: message.id } }
            }
            MessageActions { message: message.clone(), mine }
        }
    }
}
