//! Emoji seçici. Emojiler işletim sisteminin yazı tipiyle çizilir.

use shared::ts;
use dioxus::prelude::*;

/// Mesajın üstündeki hızlı tepkiler.
pub const QUICK_EMOJI: [&str; 6] = ["👍", "❤️", "😂", "😮", "😢", "🙏"];

fn groups() -> [(&'static str, &'static str); 6] {
    [
        (ts!("Yüzler", "Faces"), "😀 😃 😄 😁 😆 😅 😂 🤣 😊 🙂 😉 😍 🥰 😘 😋 😛 😜 🤪 🤗 🤔 🤨 😐 🙄 😏 😴 😷 🤒 🤯 😎 🤓 🥳 😕 😟 😮 😲 🥺 😢 😭 😱 😤 😡 🤬 😈 💀 🤡 👻 🤖"),
        (ts!("Eller", "Hands"), "👍 👎 👌 ✌️ 🤞 🤟 👈 👉 👆 👇 ✋ 👋 👏 🙌 👐 🤝 🙏 💪 ✍️ 🫡 👀 🧠"),
        (ts!("Kalpler", "Hearts"), "❤️ 🧡 💛 💚 💙 💜 🖤 🤍 💔 💕 💯 ✨ ⭐ 🔥 💥 💤"),
        (ts!("Doğa ve yemek", "Nature and food"), "🐶 🐱 🐭 🐰 🦊 🐻 🐼 🐸 🐵 🐔 🐧 🦆 🦉 🐢 🐙 🦀 🌸 🌹 🌳 🌈 ☀️ 🌙 ❄️ 🍎 🍓 🍉 🍕 🍔 🍟 🥐 🍰 🎂 🍫 ☕ 🍵 🥤"),
        (ts!("Etkinlik ve eşya", "Activities and objects"), "⚽ 🏀 🏆 🥇 🎮 🎲 🎯 🎨 🎬 🎵 🎸 📷 💻 📱 ⌨️ 💡 🔧 📚 📝 📌 📎 📅 ⏰ 🔒 🔑 🎁 🎉 🎈 🚀 🚗 ✈️ 🏠 💰"),
        (ts!("İşaretler", "Symbols"), "✅ ❌ ❓ ❗ ⚠️ 🚫 ➕ ➖ ➡️ ⬅️ 🔴 🟡 🟢 🔵 🏁 🇹🇷"),
    ]
}

/// `x`, `y`: açan düğmenin ekrandaki yeri. Pencere ekranın dışına taşmaz.
#[component]
pub fn EmojiPicker(x: f64, y: f64, on_pick: EventHandler<String>, on_close: EventHandler<()>) -> Element {
    rsx! {
        div { class: "menu-backdrop", onclick: move |_| on_close.call(()) }
        div { class: "emoji-picker", role: "dialog", aria_label: ts!("Emoji seç", "Pick an emoji"), tabindex: "-1",
            style: "left: clamp(8px, {x - 300.0}px, calc(100vw - 340px)); top: clamp(8px, {y - 370.0}px, calc(100vh - 360px));",
            onmounted: move |e| async move { let _ = e.set_focus(true).await; },
            onkeydown: move |e| if e.key() == Key::Escape { on_close.call(()) },
            for (title, list) in groups() {
                section { key: "{title}",
                    h3 { class: "muted", "{title}" }
                    div { class: "emoji-grid",
                        for e in list.split(' ') {
                            button { key: "{e}", title: "{e}", onclick: move |_| on_pick.call(e.to_string()), "{e}" }
                        }
                    }
                }
            }
        }
    }
}
