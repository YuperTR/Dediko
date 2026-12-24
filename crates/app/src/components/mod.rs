mod emoji;
mod icon;
mod layout_picker;
mod markdown;
mod sticker;

use shared::ts;
use dioxus::prelude::*;
use shared::{Presence, Status};

use crate::api::asset_url;

pub use emoji::{EmojiPicker, QUICK_EMOJI};
pub use icon::{Glyph, Icon};
pub use layout_picker::LayoutPicker;
pub use markdown::Markdown;
pub use sticker::{StickerImage, StickerPicker};

/// İsimden üretilen sabit renk tonu; herkesin rengi hep aynı kalır.
pub fn name_hue(name: &str) -> u32 {
    name.bytes().fold(0u32, |acc, b| acc.wrapping_mul(31).wrapping_add(b as u32)) % 360
}

/// Profil fotoğrafı; yoksa adın baş harfi renkli bir dairede.
#[component]
pub fn Avatar(name: String, url: Option<String>, #[props(default = 40)] size: u32, presence: Option<Presence>) -> Element {
    let initial = name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
    let hue = name_hue(&name);

    rsx! {
        div { class: "avatar", style: "width: {size}px; height: {size}px;",
            if let Some(url) = url {
                img { src: asset_url(&url), alt: "{name}" }
            } else {
                div { class: "avatar-fallback",
                    style: "background: hsl({hue} 55% 45%); font-size: {size * 2 / 5}px;",
                    "{initial}"
                }
            }
            if let Some(p) = presence {
                span { class: "presence-dot presence-{p.as_str()}" }
            }
        }
    }
}

/// Kullanıcının kendi durumu, başkalarına nasıl göründüğüne çevrilmiş hali.
pub fn presence_of(status: Status) -> Presence {
    match status {
        Status::Online => Presence::Online,
        Status::Idle => Presence::Idle,
        Status::Dnd => Presence::Dnd,
        Status::Invisible => Presence::Offline,
    }
}

/// Okunmamış ya da anma sayısı. Sıfırsa görünmez.
#[component]
pub fn CountBadge(count: i64, label: &'static str, #[props(default = "badge")] class: &'static str) -> Element {
    rsx! {
        if count > 0 {
            span { class, title: "{count} {label}", if count > 99 { "99+" } else { "{count}" } }
        }
    }
}

/// Hata mesajı kutusu.
#[component]
pub fn ErrorBox(message: Option<String>) -> Element {
    rsx! {
        if let Some(message) = message {
            div { class: "error-box", role: "alert", "{message}" }
        }
    }
}

/// Sunucu ikonu; yoksa adın baş harfleri ("Rust Kulübü" → "RK").
#[component]
pub fn ServerIcon(name: String, url: Option<String>, #[props(default = 48)] size: u32) -> Element {
    let initials: String = name
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(3)
        .collect::<String>()
        .to_uppercase();
    rsx! {
        div { class: "server-icon", style: "width: {size}px; height: {size}px;", title: "{name}",
            if let Some(url) = url {
                img { src: asset_url(&url), alt: "{name}" }
            } else {
                span { style: "font-size: {size * 3 / 10}px;", "{initials}" }
            }
        }
    }
}

/// Ekranın ortasında açılan pencere. Dışına tıklamak ya da Esc kapatır.
#[component]
pub fn Modal(title: String, on_close: EventHandler<()>, children: Element) -> Element {
    rsx! {
        div { class: "modal-backdrop",
            onclick: move |_| on_close.call(()),
            onkeydown: move |e| if e.key() == Key::Escape { on_close.call(()) },
            div { class: "modal", role: "dialog", aria_label: "{title}", tabindex: "-1",
                // Odak pencereye geçsin: Esc çalışsın, varsa ilk kutuya yazılabilsin.
                onmounted: move |_| {
                    document::eval("const m = document.querySelector('.modal'); (m?.querySelector('[autofocus]') ?? m)?.focus()");
                },
                // İçeriğe tıklamak pencereyi kapatmasın.
                onclick: move |e| e.stop_propagation(),
                header {
                    h2 { "{title}" }
                    button { class: "icon-button", aria_label: ts!("Kapat", "Close"), onclick: move |_| on_close.call(()), Icon { glyph: Glyph::Close } }
                }
                {children}
            }
        }
    }
}

/// Bir düğmenin yanında açılan menü; konumunu bulunduğu yerin CSS'i verir.
/// Dışına tıklamak ya da Esc kapatır.
#[component]
pub fn Menu(label: String, on_close: EventHandler<()>, children: Element) -> Element {
    rsx! {
        div { class: "menu-backdrop", onclick: move |_| on_close.call(()) }
        div { class: "menu", role: "group", aria_label: "{label}", tabindex: "-1",
            onmounted: move |e| async move { let _ = e.set_focus(true).await; },
            onkeydown: move |e| if e.key() == Key::Escape { on_close.call(()) },
            {children}
        }
    }
}

/// Dosyanın içeriğini okur. `FileData::read_bytes`, okunamayan dosyada (sürüklenen
/// klasör, bu arada silinmiş dosya) hiç yanıt vermediği için tarayıcıya doğrudan sorulur.
pub async fn read_file(file: &dioxus::html::FileData) -> Result<Vec<u8>, String> {
    let failed = || ts!("Dosya okunamadı. Klasörler eklenemez.", "Couldn't read the file. Folders can't be added.").to_string();
    #[cfg(target_arch = "wasm32")]
    if let Some(f) = file.inner().downcast_ref::<web_sys::File>() {
        let buffer = wasm_bindgen_futures::JsFuture::from(f.array_buffer()).await.map_err(|_| failed())?;
        return Ok(js_sys::Uint8Array::new(&buffer).to_vec());
    }
    file.read_bytes().await.map(|b| b.to_vec()).map_err(|_| failed())
}

/// Seçilen resmi okuyup türünü ve boyutunu kontrol eder.
pub async fn read_image(file: dioxus::html::FileData) -> Result<(Vec<u8>, String), String> {
    let content_type = file.content_type().unwrap_or_default();
    if !shared::AVATAR_TYPES.contains(&content_type.as_str()) {
        return Err(ts!("Sadece PNG, JPEG, WebP ya da GIF yüklenebilir.", "Only PNG, JPEG, WebP or GIF can be uploaded.").into());
    }
    if file.size() > shared::AVATAR_MAX_BYTES as u64 {
        return Err(ts!("Resim en fazla 5 MB olabilir.", "Images can be at most 5 MB.").into());
    }
    let bytes = read_file(&file).await?;
    Ok((bytes, content_type))
}

/// Verilen ekran noktasında açılan menü (mesaj işlemleri gibi).
#[component]
pub fn PointMenu(label: String, x: f64, y: f64, on_close: EventHandler<()>, children: Element) -> Element {
    rsx! {
        div { class: "menu-backdrop", onclick: move |_| on_close.call(()) }
        div { class: "menu point-menu", role: "group", aria_label: "{label}", tabindex: "-1",
            style: "left: clamp(8px, {x - 190.0}px, calc(100vw - 228px)); top: clamp(8px, {y + 12.0}px, calc(100vh - 240px));",
            onmounted: move |e| async move { let _ = e.set_focus(true).await; },
            onkeydown: move |e| if e.key() == Key::Escape { on_close.call(()) },
            {children}
        }
    }
}

/// Metni panoya kopyalar.
pub fn copy_to_clipboard(text: &str) {
    let text = serde_json::to_string(text).unwrap_or_default();
    document::eval(&format!("navigator.clipboard.writeText({text})"));
}

/// Sunucudan UTC gelen zamanı kullanıcının yerel saatiyle biçimlendirir.
pub fn local_time(t: chrono::DateTime<chrono::Utc>, fmt: &str) -> String {
    t.with_timezone(&chrono::Local).format(fmt).to_string()
}

/// Sohbet listesindeki kısa tarih: bugünse saat, dünse "Dün", daha eskiyse gün.
pub fn short_date(t: chrono::DateTime<chrono::Utc>) -> String {
    let day = t.with_timezone(&chrono::Local).date_naive();
    let today = chrono::Local::now().date_naive();
    if day == today {
        local_time(t, "%H:%M")
    } else if Some(day) == today.pred_opt() {
        ts!("Dün", "Yesterday").into()
    } else {
        local_time(t, "%d.%m.%Y")
    }
}
