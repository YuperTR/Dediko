//! İstemci (app) ve sunucu (server) arasında ortak kullanılan tipler.
//! Bu crate hem tarayıcıda (WASM) hem sunucuda derlenir, o yüzden
//! sadece platformdan bağımsız bağımlılıklar kullanır.

mod admin;
mod audit;
mod sticker;
mod auth;
mod call;
mod double_option;
pub mod i18n;
pub mod markdown;
pub mod message;
pub mod roles;
pub mod server;
pub mod social;
pub mod user;
pub mod ws;

use serde::{Deserialize, Serialize};

pub use admin::*;
pub use audit::*;
pub use sticker::*;
pub use auth::*;
pub use call::*;
pub use message::*;
pub use roles::*;
pub use server::*;
pub use social::*;
pub use user::*;
pub use ws::*;

/// Ayarlarda ve veritabanında metin olarak saklanan enum'lar için ortak yardımcı.
macro_rules! text_enum {
    ($(#[$meta:meta])* $name:ident { $($(#[$vmeta:meta])* $variant:ident => $text:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($(#[$vmeta])* $variant),+ }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$variant),+];

            pub fn as_str(self) -> &'static str {
                match self { $($name::$variant => $text),+ }
            }

            pub fn parse(s: &str) -> Option<Self> {
                match s { $($text => Some($name::$variant),)+ _ => None }
            }
        }
    };
}
pub(crate) use text_enum;

text_enum! {
    /// Kullanıcının seçtiği arayüz düzeni.
    Layout {
        /// WhatsApp tarzı
        Chat => "chat",
        /// Discord tarzı
        Server => "server",
        /// Slack tarzı
        Workspace => "workspace",
    }
}

impl Default for Layout {
    fn default() -> Self {
        Layout::Server
    }
}

impl Layout {
    pub fn label(self) -> &'static str {
        match self {
            Layout::Chat => ts!("Sohbet düzeni", "Chat layout"),
            Layout::Server => ts!("Sunucu düzeni", "Server layout"),
            Layout::Workspace => ts!("Çalışma alanı düzeni", "Workspace layout"),
        }
    }
}

/// `GET /api/health` yanıtı.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Health {
    pub status: String,
    pub database: bool,
    pub version: String,
}

/// Sunucunun hata yanıtı. Tüm hatalı isteklerde gövde bu biçimdedir.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ApiError {
    /// Makine için: "invalid_credentials", "username_taken" vb.
    pub code: String,
    /// Kullanıcıya gösterilecek Türkçe mesaj.
    pub message: String,
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}
