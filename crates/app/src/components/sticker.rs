//! Hazır çıkartmalar: seçici ve mesajdaki görüntüsü. Görseller `assets/stickers/` altında.

use dioxus::prelude::*;
use shared::{STICKERS, Sticker, ts};

const STICKER_DIR: Asset = asset!("/assets/stickers", AssetOptions::folder());

fn url(id: &str) -> String {
    format!("{STICKER_DIR}/{id}.svg")
}

/// Mesajdaki çıkartma. Bilinmeyen ad gelirse (eski sürüm) adı yazılır.
#[component]
pub fn StickerImage(id: String, #[props(default = 150)] size: u32) -> Element {
    match Sticker::find(&id) {
        Some(s) => rsx! {
            img { class: "sticker", src: url(s.id), alt: s.label(), title: s.name(), width: "{size}", height: "{size}", draggable: "false" }
        },
        None => rsx! { span { class: "muted", "{id}" } },
    }
}

/// `x`, `y`: açan düğmenin ekrandaki yeri. Seçilince adı döner.
#[component]
pub fn StickerPicker(x: f64, y: f64, on_pick: EventHandler<String>, on_close: EventHandler<()>) -> Element {
    rsx! {
        div { class: "menu-backdrop", onclick: move |_| on_close.call(()) }
        div { class: "emoji-picker sticker-picker", role: "dialog", aria_label: ts!("Çıkartma gönder", "Send a sticker"), tabindex: "-1",
            style: "left: clamp(8px, {x - 300.0}px, calc(100vw - 340px)); top: clamp(8px, {y - 370.0}px, calc(100vh - 360px));",
            onmounted: move |e| async move { let _ = e.set_focus(true).await; },
            onkeydown: move |e| if e.key() == Key::Escape { on_close.call(()) },
            h3 { class: "muted", {ts!("Çıkartmalar", "Stickers")} }
            div { class: "sticker-grid",
                for s in STICKERS {
                    button { key: "{s.id}", title: s.name(), aria_label: s.name(), onclick: move |_| on_pick.call(s.id.to_string()),
                        img { src: url(s.id), alt: "", width: "84", height: "84", draggable: "false" }
                    }
                }
            }
        }
    }
}
