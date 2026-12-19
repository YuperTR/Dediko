//! Mesajlar.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const MESSAGE_MAX: usize = 4000;
/// Bir seferde yüklenen en fazla mesaj sayısı.
pub const MESSAGE_PAGE: i64 = 50;

/// Mesajın yazarı. Mesajın içine gömülü; ayrı bir istek gerekmesin diye.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MessageAuthor {
    pub id: Uuid,
    pub username: String,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
}

impl MessageAuthor {
    pub fn name(&self) -> &str {
        self.display_name.as_deref().unwrap_or(&self.username)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Message {
    /// UUID v7: zamana göre sıralanır, sayfalamada imleç olarak kullanılır.
    pub id: Uuid,
    /// Kanalın ya da sohbetin (DM) id'si.
    pub channel_id: Uuid,
    pub author: MessageAuthor,
    pub content: String,
    pub edited_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SendMessage {
    pub content: String,
    /// İstemcinin ürettiği geçici kimlik. Aynı mesaj iki kez gönderilirse
    /// (ör. ağ hatasından sonra tekrar deneme) sunucu ikincisini kaydetmez.
    #[serde(default)]
    pub nonce: Option<Uuid>,
}

/// `GET /api/channels/{id}/messages?before=...&limit=...`
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MessageQuery {
    /// Bu mesajdan daha eskiler. Yoksa en yeniler.
    pub before: Option<Uuid>,
    pub limit: Option<i64>,
}

/// Mesaj içeriğini temizler ve kontrol eder.
pub fn clean_message(content: &str) -> Result<String, &'static str> {
    // Sondaki boşluklar ve satırlar atılır, baştaki girinti korunur (kod blokları için).
    let content = content.trim_end().trim_start_matches(['\n', '\r']).to_string();
    if content.trim().is_empty() {
        return Err("Boş mesaj gönderilemez.");
    }
    if content.chars().count() > MESSAGE_MAX {
        return Err("Mesaj en fazla 4000 karakter olabilir.");
    }
    Ok(content)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleaning() {
        assert_eq!(clean_message("  merhaba  \n\n").unwrap(), "  merhaba");
        assert_eq!(clean_message("\n\nkod\n  girinti").unwrap(), "kod\n  girinti");
        assert!(clean_message(" \n ").is_err());
        assert!(clean_message(&"a".repeat(4001)).is_err());
    }
}
