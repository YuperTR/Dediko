//! Markdown ağacını (shared::markdown) elemanlara çizer. Metin hiçbir zaman HTML
//! olarak yorumlanmaz.

use dioxus::prelude::*;
use shared::{
    MessageAuthor,
    markdown::{Block, Inline, parse},
};
use uuid::Uuid;

/// `people`: metinde anılabilecek kişiler; burada olmayan "@ad" düz metin kalır.
/// `me`: bana yapılan anmalar daha belirgin görünür.
#[component]
pub fn Markdown(content: String, people: Vec<MessageAuthor>, me: Option<Uuid>) -> Element {
    rsx! {
        for (i, block) in parse(&content).into_iter().enumerate() {
            match block {
                Block::Text(list) => rsx! { span { key: "{i}", {inline(&list, &people, me)} } },
                Block::Quote(list) => rsx! { blockquote { key: "{i}", {inline(&list, &people, me)} } },
                Block::Code { lang, text } => rsx! {
                    pre { key: "{i}", "data-lang": "{lang}", code { "{text}" } }
                },
            }
        }
    }
}

fn inline(list: &[Inline], people: &[MessageAuthor], me: Option<Uuid>) -> Element {
    rsx! {
        for (i, x) in list.iter().enumerate() {
            match x {
                Inline::Text(s) => rsx! { "{s}" },
                Inline::Bold(v) => rsx! { strong { key: "{i}", {inline(v, people, me)} } },
                Inline::Italic(v) => rsx! { em { key: "{i}", {inline(v, people, me)} } },
                Inline::Strike(v) => rsx! { s { key: "{i}", {inline(v, people, me)} } },
                Inline::Spoiler(v) => rsx! { Spoiler { key: "{i}", {inline(v, people, me)} } },
                Inline::Code(s) => rsx! { code { key: "{i}", "{s}" } },
                Inline::Link(url) => rsx! { a { key: "{i}", href: "{url}", target: "_blank", rel: "noopener noreferrer", "{url}" } },
                Inline::Everyone => rsx! { span { key: "{i}", class: "mention me", "@herkes" } },
                Inline::Mention(name) => match people.iter().find(|p| p.username.eq_ignore_ascii_case(name)) {
                    Some(p) => rsx! {
                        span { key: "{i}", class: if Some(p.id) == me { "mention me" } else { "mention" }, title: "@{p.username}", "@{p.name()}" }
                    },
                    None => rsx! { "@{name}" },
                },
            }
        }
    }
}

/// Tıklanana kadar kapalı duran metin.
#[component]
fn Spoiler(children: Element) -> Element {
    let mut open = use_signal(|| false);
    rsx! {
        span {
            class: if open() { "spoiler open" } else { "spoiler" },
            role: "button", tabindex: "0",
            title: if !open() { "Göstermek için tıkla" },
            aria_label: if !open() { "Spoiler, göstermek için tıkla" },
            onclick: move |_| open.set(true),
            onkeydown: move |e| if e.key() == Key::Enter { open.set(true) },
            span { aria_hidden: !open(), {children} }
        }
    }
}
