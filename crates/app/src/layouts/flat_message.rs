//! Düz mesaj satırı: solda avatar, yanında ad, saat ve metin.
//! Sunucu ve Çalışma alanı düzenleri kullanır; farkları CSS'te.

use dioxus::prelude::*;
use shared::Message;

use crate::components::{Avatar, local_time};

#[component]
pub fn FlatMessage(message: Message, grouped: bool, mine: bool) -> Element {
    let time = local_time(message.created_at, "%H:%M");
    let full_time = local_time(message.created_at, "%d.%m.%Y %H:%M");
    let name = message.author.name().to_string();
    let class = match (grouped, mine) {
        (true, true) => "message grouped mine",
        (true, false) => "message grouped",
        (false, true) => "message mine",
        (false, false) => "message",
    };
    rsx! {
        article { class,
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
                        span { class: "message-author", "{name}" }
                        time { class: "muted", title: "{full_time}", "{time}" }
                    }
                }
                // Markdown 9. günde; şimdilik düz metin, satır sonları korunur.
                div { class: "message-content", "{message.content}" }
            }
        }
    }
}
