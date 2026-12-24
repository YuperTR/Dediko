//! Sunucular, kategoriler, kanallar, üyeler ve davetler.

use crate::ts;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{Override, PublicUser, Role, Standing, text_enum};

pub const SERVER_NAME_MIN: usize = 2;
pub const SERVER_NAME_MAX: usize = 100;
pub const CATEGORY_NAME_MAX: usize = 50;
pub const CHANNEL_NAME_MAX: usize = 100;
pub const CHANNEL_TOPIC_MAX: usize = 1024;

text_enum! {
    ChannelKind {
        Text => "text",
        /// Sadece yetkililer yazabilir (#18)
        Announcement => "announcement",
        /// Sesli kanal (#53, P2)
        Voice => "voice",
    }
}

impl ChannelKind {
    pub fn label(self) -> &'static str {
        match self {
            ChannelKind::Text => ts!("Metin kanalı", "Text channel"),
            ChannelKind::Announcement => ts!("Duyuru kanalı", "Announcement channel"),
            ChannelKind::Voice => ts!("Sesli kanal", "Voice channel"),
        }
    }
}

/// Sunucu listesinde görünen özet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ServerSummary {
    pub id: Uuid,
    pub name: String,
    pub icon_url: Option<String>,
    pub owner_id: Uuid,
}

/// Bir sunucunun yapısı: kategoriler, roller ve isteyen kişinin görebildiği kanallar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ServerDetail {
    pub id: Uuid,
    pub name: String,
    pub icon_url: Option<String>,
    pub owner_id: Uuid,
    pub is_public: bool,
    /// Keşfet sayfasında görünen kısa tanıtım.
    #[serde(default)]
    pub description: String,
    pub member_count: i64,
    pub created_at: DateTime<Utc>,
    /// `position` sırasına göre
    pub categories: Vec<Category>,
    /// `position` sırasına göre; kategorisiz kanallar `category_id: None`
    pub channels: Vec<Channel>,
    /// En üstteki rol önce; sonuncusu varsayılan rol (@herkes).
    pub roles: Vec<Role>,
}

impl ServerDetail {
    pub fn summary(&self) -> ServerSummary {
        ServerSummary {
            id: self.id,
            name: self.name.clone(),
            icon_url: self.icon_url.clone(),
            owner_id: self.owner_id,
        }
    }

    /// Belirli bir kategorinin (None: kategorisiz) kanalları.
    pub fn channels_in(&self, category_id: Option<Uuid>) -> impl Iterator<Item = &Channel> {
        self.channels.iter().filter(move |c| c.category_id == category_id)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Category {
    pub id: Uuid,
    pub server_id: Uuid,
    pub name: String,
    pub position: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Channel {
    pub id: Uuid,
    pub server_id: Uuid,
    pub category_id: Option<Uuid>,
    pub name: String,
    pub kind: ChannelKind,
    pub topic: Option<String>,
    /// Özel kanalı sadece `overrides`'ta izin verilen roller (ve yöneticiler) görür.
    pub is_private: bool,
    pub position: i32,
    pub overrides: Vec<Override>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Member {
    pub user: PublicUser,
    pub nickname: Option<String>,
    pub joined_at: DateTime<Utc>,
    #[serde(flatten)]
    pub standing: Standing,
}

impl Member {
    pub fn name(&self) -> &str {
        self.nickname.as_deref().unwrap_or_else(|| self.user.name())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateServer {
    pub name: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateServer {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_public: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// Sunucu tanıtımının en uzun hali (karakter).
pub const SERVER_DESCRIPTION_MAX: usize = 300;

/// Keşfet sayfasındaki herkese açık bir sunucu.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiscoverServer {
    pub server: ServerSummary,
    pub description: String,
    pub member_count: i64,
    pub created_at: DateTime<Utc>,
    /// İsteyen kişi zaten üye.
    pub joined: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateCategory {
    pub name: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateCategory {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateChannel {
    pub name: String,
    pub kind: ChannelKind,
    #[serde(default)]
    pub category_id: Option<Uuid>,
    #[serde(default)]
    pub topic: Option<String>,
    #[serde(default)]
    pub is_private: bool,
    #[serde(default)]
    pub overrides: Vec<Override>,
}

/// Gönderilmeyen alanlar değişmez. `topic: Some("")` konuyu siler.
/// `category_id`: alan yoksa değişmez, `null` ise kanal kategorisiz olur.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateChannel {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub topic: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", with = "crate::double_option")]
    pub category_id: Option<Option<Uuid>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_private: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<i32>,
    /// Verilirse kanalın bütün rol izinlerinin yerine geçer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overrides: Option<Vec<Override>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CreateInvite {
    /// None: sınırsız kullanım
    pub max_uses: Option<i32>,
    /// None: süresiz
    pub expires_in_hours: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Invite {
    pub code: String,
    pub server_id: Uuid,
    pub created_by: Uuid,
    pub max_uses: Option<i32>,
    pub uses: i32,
    pub expires_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

/// Davet bağlantısı açılınca gösterilen önizleme.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InvitePreview {
    pub code: String,
    pub server: ServerSummary,
    pub member_count: i64,
    pub expires_at: Option<DateTime<Utc>>,
    pub already_member: bool,
}

/// Kanal adını Discord ve Slack'teki gibi düzenler: küçük harf, boşluklar tire.
/// Türkçe karakterler korunur ("Genel Sohbet" → "genel-sohbet").
pub fn normalize_channel_name(name: &str) -> String {
    let mut out = String::new();
    for c in name.trim().chars() {
        if c.is_whitespace() || c == '-' {
            if !out.ends_with('-') && !out.is_empty() {
                out.push('-');
            }
        } else if c.is_alphanumeric() || c == '_' {
            // Türkçe 'I' → 'ı' kuralı: Rust'ın to_lowercase'i 'I' → 'i' yapar.
            match c {
                'I' => out.push('ı'),
                'İ' => out.push('i'),
                _ => out.extend(c.to_lowercase()),
            }
        }
    }
    out.trim_end_matches('-').to_string()
}

/// Aramada karşılaştırmak için: küçük harf, ı/I/İ/i aynı sayılır
/// ("irem" yazınca "Irem" de "İrem" de bulunur).
pub fn search_key(text: &str) -> String {
    text.chars()
        .flat_map(|c| match c {
            'I' | 'ı' | 'İ' => 'i'.to_lowercase(),
            _ => c.to_lowercase(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_ignores_case_and_dots() {
        assert_eq!(search_key("İREM Işık"), "irem işik");
        assert!(search_key("Irem").contains(&search_key("irem")));
    }

    #[test]
    fn channel_names() {
        assert_eq!(normalize_channel_name("  Genel Sohbet "), "genel-sohbet");
        assert_eq!(normalize_channel_name("ISPARTA İzmir"), "ısparta-izmir");
        assert_eq!(normalize_channel_name("a -- b!!"), "a-b");
        assert_eq!(normalize_channel_name("!!!"), "");
    }
}
