use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{Layout, text_enum};

pub const DISPLAY_NAME_MAX: usize = 32;
pub const ABOUT_MAX: usize = 190;
pub const CUSTOM_STATUS_MAX: usize = 128;
pub const AVATAR_MAX_BYTES: usize = 5 * 1024 * 1024;
pub const AVATAR_TYPES: &[&str] = &["image/png", "image/jpeg", "image/webp", "image/gif"];

text_enum! {
    /// Kullanıcının seçtiği durum.
    Status {
        Online => "online",
        Idle => "idle",
        Dnd => "dnd",
        /// Başkalarına çevrimdışı görünür.
        Invisible => "invisible",
    }
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Status::Online => "Çevrimiçi",
            Status::Idle => "Boşta",
            Status::Dnd => "Rahatsız etmeyin",
            Status::Invisible => "Görünmez",
        }
    }
}

/// Başkalarının gördüğü durum. "Görünmez" dışarıya hiç sızmaz, "çevrimdışı" olur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Presence {
    Online,
    Idle,
    Dnd,
    Offline,
}

impl Presence {
    pub fn label(self) -> &'static str {
        match self {
            Presence::Online => "Çevrimiçi",
            Presence::Idle => "Boşta",
            Presence::Dnd => "Rahatsız etmeyin",
            Presence::Offline => "Çevrimdışı",
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Presence::Online => "online",
            Presence::Idle => "idle",
            Presence::Dnd => "dnd",
            Presence::Offline => "offline",
        }
    }
}

text_enum! {
    Theme {
        Light => "light",
        Dark => "dark",
    }
}

text_enum! {
    Density {
        Compact => "compact",
        Cozy => "cozy",
    }
}

/// Giriş yapmış kullanıcının kendisi hakkındaki tüm bilgiler (ayarlar dahil).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Me {
    pub id: Uuid,
    pub username: String,
    pub email: String,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub about: String,
    pub status: Status,
    pub custom_status: Option<String>,
    pub settings: Settings,
    pub created_at: DateTime<Utc>,
}

impl Me {
    pub fn name(&self) -> &str {
        self.display_name.as_deref().unwrap_or(&self.username)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub layout: Layout,
    pub theme: Theme,
    pub font_scale: f32,
    pub density: Density,
    pub locale: String,
    /// "Yazıyor..." göstergesi. Varsayılan kapalı.
    pub show_typing: bool,
    /// Okundu bilgisi. Kapalıysa başkalarınınkini de göremez. Varsayılan kapalı.
    pub send_read_receipts: bool,
}

/// Başka bir kullanıcının herkese açık profili.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PublicUser {
    pub id: Uuid,
    pub username: String,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub about: String,
    pub presence: Presence,
    pub custom_status: Option<String>,
}

impl PublicUser {
    pub fn name(&self) -> &str {
        self.display_name.as_deref().unwrap_or(&self.username)
    }
}

/// `PATCH /api/users/me`. Gönderilmeyen alanlar değişmez.
/// `display_name: Some("")` görünen adı siler.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateProfile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
}

/// `PUT /api/users/me/status`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateStatus {
    pub status: Status,
    /// Boş ya da `None` ise özel durum silinir.
    pub custom_status: Option<String>,
}

/// `PATCH /api/users/me/settings`. Gönderilmeyen alanlar değişmez.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<Layout>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<Theme>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_scale: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub density: Option<Density>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_typing: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub send_read_receipts: Option<bool>,
}
