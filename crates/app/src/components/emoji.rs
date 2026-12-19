//! Emoji seçici. Emojiler işletim sisteminin yazı tipiyle çizilir.

use dioxus::prelude::*;

/// Mesajın üstündeki hızlı tepkiler.
pub const QUICK_EMOJI: [&str; 6] = ["👍", "❤️", "😂", "😮", "😢", "🙏"];

const GROUPS: [(&str, &str); 6] = [
    ("Yüzler", "😀 😃 😄 😁 😆 😅 😂 🤣 😊 🙂 😉 😍 🥰 😘 😋 😛 😜 🤪 🤗 🤔 🤨 😐 🙄 😏 😴 😷 🤒 🤯 😎 🤓 🥳 😕 😟 😮 😲 🥺 😢 😭 😱 😤 😡 🤬 😈 💀 🤡 👻 🤖"),
    ("Eller", "👍 👎 👌 ✌️ 🤞 🤟 👈 👉 👆 👇 ✋ 👋 👏 🙌 👐 🤝 🙏 💪 ✍️ 🫡 👀 🧠"),
    ("Kalpler", "❤️ 🧡 💛 💚 💙 💜 🖤 🤍 💔 💕 💯 ✨ ⭐ 🔥 💥 💤"),
    ("Doğa ve yemek", "🐶 🐱 🐭 🐰 🦊 🐻 🐼 🐸 🐵 🐔 🐧 🦆 🦉 🐢 🐙 🦀 🌸 🌹 🌳 🌈 ☀️ 🌙 ❄️ 🍎 🍓 🍉 🍕 🍔 🍟 🥐 🍰 🎂 🍫 ☕ 🍵 🥤"),
    ("Etkinlik ve eşya", "⚽ 🏀 🏆 🥇 🎮 🎲 🎯 🎨 🎬 🎵 🎸 📷 💻 📱 ⌨️ 💡 🔧 📚 📝 📌 📎 📅 ⏰ 🔒 🔑 🎁 🎉 🎈 🚀 🚗 ✈️ 🏠 💰"),
    ("İşaretler", "✅ ❌ ❓ ❗ ⚠️ 🚫 ➕ ➖ ➡️ ⬅️ 🔴 🟡 🟢 🔵 🏁 🇹🇷"),
];

/// `x`, `y`: açan düğmenin ekrandaki yeri. Pencere ekranın dışına taşmaz.
#[component]
pub fn EmojiPicker(x: f64, y: f64, on_pick: EventHandler<String>, on_close: EventHandler<()>) -> Element {
    rsx! {
        div { class: "menu-backdrop", onclick: move |_| on_close.call(()) }
        div { class: "emoji-picker", role: "dialog", aria_label: "Emoji seç", tabindex: "-1",
            style: "left: clamp(8px, {x - 300.0}px, calc(100vw - 340px)); top: clamp(8px, {y - 370.0}px, calc(100vh - 360px));",
            onmounted: move |e| async move { let _ = e.set_focus(true).await; },
            onkeydown: move |e| if e.key() == Key::Escape { on_close.call(()) },
            for (title, list) in GROUPS {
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
