use dioxus::prelude::*;
use shared::{Presence, Status};

use crate::api::asset_url;

/// Profil fotoğrafı; yoksa adın baş harfi renkli bir dairede.
#[component]
pub fn Avatar(name: String, url: Option<String>, #[props(default = 40)] size: u32, presence: Option<Presence>) -> Element {
    let initial = name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
    // İsimden sabit bir renk üret, böylece herkesin rengi hep aynı kalır.
    let hue = name.bytes().fold(0u32, |acc, b| acc.wrapping_mul(31).wrapping_add(b as u32)) % 360;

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

/// Hata mesajı kutusu.
#[component]
pub fn ErrorBox(message: Option<String>) -> Element {
    rsx! {
        if let Some(message) = message {
            div { class: "error-box", role: "alert", "{message}" }
        }
    }
}
