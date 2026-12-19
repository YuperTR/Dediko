//! Markdown ağacını (shared::markdown) elemanlara çizer. Metin hiçbir zaman HTML
//! olarak yorumlanmaz.

use shared::t;
use shared::ts;
use dioxus::prelude::*;
use shared::{
    MessageAuthor, RoleMention,
    markdown::{Block, Inline, parse},
};
use uuid::Uuid;

/// `people`: metinde anılabilecek kişiler; burada olmayan "@ad" düz metin kalır.
/// `roles` ve `everyone` da öyle: izni olmayanın yazdığı "@herkes" anma değildir.
/// `me`: bana yapılan anmalar daha belirgin görünür.
#[component]
pub fn Markdown(
    content: String,
    people: Vec<MessageAuthor>,
    #[props(default)] roles: Vec<RoleMention>,
    #[props(default = true)] everyone: bool,
    me: Option<Uuid>,
) -> Element {
    let who = Mentioned { people: &people, roles: &roles, everyone, me };
    rsx! {
        for (i, block) in parse(&content).into_iter().enumerate() {
            match block {
                Block::Text(list) => rsx! { span { key: "{i}", {inline(&list, &who)} } },
                Block::Quote(list) => rsx! { blockquote { key: "{i}", {inline(&list, &who)} } },
                Block::Code { lang, text } => rsx! {
                    pre { key: "{i}", "data-lang": "{lang}", code { "{text}" } }
                },
            }
        }
    }
}

struct Mentioned<'a> {
    people: &'a [MessageAuthor],
    roles: &'a [RoleMention],
    everyone: bool,
    me: Option<Uuid>,
}

fn inline(list: &[Inline], who: &Mentioned) -> Element {
    rsx! {
        for (i, x) in list.iter().enumerate() {
            match x {
                Inline::Text(s) => rsx! { "{s}" },
                Inline::Bold(v) => rsx! { strong { key: "{i}", {inline(v, who)} } },
                Inline::Italic(v) => rsx! { em { key: "{i}", {inline(v, who)} } },
                Inline::Strike(v) => rsx! { s { key: "{i}", {inline(v, who)} } },
                Inline::Spoiler(v) => rsx! { Spoiler { key: "{i}", {inline(v, who)} } },
                Inline::Code(s) => rsx! { code { key: "{i}", "{s}" } },
                Inline::Link(url) => rsx! { a { key: "{i}", href: "{url}", target: "_blank", rel: "noopener noreferrer", "{url}" } },
                Inline::Everyone if who.everyone => rsx! { span { key: "{i}", class: "mention me", "@herkes" } },
                Inline::Everyone => rsx! { "@herkes" },
                Inline::Mention(name) => {
                    if let Some(p) = who.people.iter().find(|p| p.username.eq_ignore_ascii_case(name)) {
                        rsx! {
                            span { key: "{i}", class: if Some(p.id) == who.me { "mention me" } else { "mention" }, title: "@{p.username}", "@{p.name()}" }
                        }
                    } else if let Some(r) = who.roles.iter().find(|r| r.is(name)) {
                        let mine = who.me.is_some_and(|me| r.members.contains(&me));
                        rsx! {
                            span { key: "{i}", class: if mine { "mention me" } else if r.color.is_some() { "mention role-mention" } else { "mention" },
                                style: r.color.as_ref().map(|c| format!("--role: {c};")), title: t!("{0} kişi", "{0} people", r.members.len()), "@{r.name}" }
                        }
                    } else {
                        rsx! { "@{name}" }
                    }
                }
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
            title: if !open() { {ts!("Göstermek için tıkla", "Click to reveal")} },
            aria_label: if !open() { {ts!("Spoiler, göstermek için tıkla", "Spoiler, click to reveal")} },
            onclick: move |_| open.set(true),
            onkeydown: move |e| if e.key() == Key::Enter { open.set(true) },
            span { aria_hidden: !open(), {children} }
        }
    }
}
