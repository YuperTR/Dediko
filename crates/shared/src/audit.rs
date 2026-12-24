//! Denetim kaydı (kim ne yaptı) ve otomatik moderasyon kuralları.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{MessageAuthor, search_key, text_enum, ts};

text_enum! {
    /// Kayda geçen işlem. Metin veritabanında da aynıdır.
    AuditAction {
        ServerUpdated => "server_updated",
        CategoryCreated => "category_created",
        CategoryUpdated => "category_updated",
        CategoryDeleted => "category_deleted",
        ChannelCreated => "channel_created",
        ChannelUpdated => "channel_updated",
        ChannelDeleted => "channel_deleted",
        RoleCreated => "role_created",
        RoleUpdated => "role_updated",
        RoleDeleted => "role_deleted",
        RoleGiven => "role_given",
        RoleTaken => "role_taken",
        MemberKicked => "member_kicked",
        MemberBanned => "member_banned",
        MemberUnbanned => "member_unbanned",
        MemberMuted => "member_muted",
        MemberUnmuted => "member_unmuted",
        InviteCreated => "invite_created",
        InviteDeleted => "invite_deleted",
        MessageDeleted => "message_deleted",
        MessagePinned => "message_pinned",
        MessageUnpinned => "message_unpinned",
        AutomodUpdated => "automod_updated",
        AutomodBlocked => "automod_blocked",
    }
}

/// Bir sayfadaki kayıt sayısı.
pub const AUDIT_PAGE: i64 = 50;

/// Denetim kaydındaki bir satır.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuditEntry {
    pub id: Uuid,
    pub action: AuditAction,
    /// İşlemi yapan; otomatik moderasyonsa boş.
    pub actor: Option<MessageAuthor>,
    /// Kanal, rol, kategori adı ya da davet kodu; o anki haliyle.
    pub target: Option<String>,
    /// İşlemden etkilenen kişi.
    pub user: Option<MessageAuthor>,
    /// Dilden bağımsız ayrıntı: değişen alanlar (`name,color`), süre (dakika), yasaklama sebebi
    /// ya da otomatik moderasyonun kuralı (`word:x`, `links`, `mentions`, `spam`).
    pub extra: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// `GET /api/servers/{id}/audit`
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AuditQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<AuditAction>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actor: Option<Uuid>,
}

pub const AUTOMOD_WORDS_MAX: usize = 200;
pub const AUTOMOD_WORD_MAX: usize = 50;
pub const AUTOMOD_MENTIONS_MAX: i32 = 50;
/// Spam: bu kadar saniyede bu kadar mesaj.
pub const SPAM_WINDOW_SECONDS: i64 = 5;
pub const SPAM_MESSAGES: i64 = 5;
/// Spam: aynı metin bu kadar saniyede bu kadar kez gönderildiyse sonraki engellenir.
pub const REPEAT_WINDOW_SECONDS: i64 = 30;
pub const REPEAT_MESSAGES: i64 = 2;

/// Bir sunucunun otomatik moderasyon kuralları. "Mesajları yönet" izni olanlara uygulanmaz.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Automod {
    /// Yasaklı kelimeler. Tam kelime olarak eşleşir; sonunda `*` varsa ekleriyle birlikte
    /// (`aptal*` → "aptallar"). Boşluklu ifadeler de yazılabilir.
    pub words: Vec<String>,
    pub block_links: bool,
    /// Çok hızlı ya da aynı mesajı tekrar tekrar göndermeyi engeller.
    pub spam: bool,
    /// Bir mesajda en fazla bu kadar kişi ve rol anılabilir.
    pub max_mentions: Option<i32>,
}

impl Automod {
    pub fn is_off(&self) -> bool {
        self.words.is_empty() && !self.block_links && !self.spam && self.max_mentions.is_none()
    }

    /// Boşlukları ve tekrarları temizler, sınırları denetler.
    pub fn clean(mut self) -> Result<Self, &'static str> {
        let mut words: Vec<String> = Vec::new();
        for w in &self.words {
            let w = w.split_whitespace().collect::<Vec<_>>().join(" ");
            if w.trim_end_matches('*').is_empty() || words.iter().any(|x| search_key(x) == search_key(&w)) {
                continue;
            }
            if w.chars().count() > AUTOMOD_WORD_MAX {
                return Err(ts!("Yasaklı kelimeler en fazla 50 karakter olabilir.", "Blocked words can be at most 50 characters."));
            }
            words.push(w);
        }
        if words.len() > AUTOMOD_WORDS_MAX {
            return Err(ts!("En fazla 200 yasaklı kelime eklenebilir.", "You can add at most 200 blocked words."));
        }
        if self.max_mentions.is_some_and(|n| !(1..=AUTOMOD_MENTIONS_MAX).contains(&n)) {
            return Err(ts!("Anma sınırı 1 ile 50 arasında olmalı.", "The mention limit must be between 1 and 50."));
        }
        self.words = words;
        Ok(self)
    }

    /// Metinde geçen ilk yasaklı kelime. Büyük/küçük harf ve i/ı önemsizdir.
    pub fn blocked_word(&self, content: &str) -> Option<&str> {
        let key = search_key(content);
        let tokens: Vec<&str> = key.split(|c: char| !c.is_alphanumeric()).filter(|t| !t.is_empty()).collect();
        self.words.iter().map(String::as_str).find(|word| {
            let (word_key, prefix) = match word.strip_suffix('*') {
                Some(w) => (search_key(w), true),
                None => (search_key(word), false),
            };
            let parts: Vec<&str> = word_key.split(|c: char| !c.is_alphanumeric()).filter(|t| !t.is_empty()).collect();
            let Some((last, first)) = parts.split_last() else { return false };
            tokens.windows(parts.len()).any(|w| {
                w[..first.len()] == *first && if prefix { w[first.len()].starts_with(last) } else { w[first.len()] == *last }
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(words: &[&str]) -> Automod {
        Automod { words: words.iter().map(|w| w.to_string()).collect(), ..Default::default() }.clean().unwrap()
    }

    #[test]
    fn whole_words_only_unless_star() {
        let r = rules(&["kötü", "aptal*"]);
        assert_eq!(r.blocked_word("Bu çok KÖTÜ!"), Some("kötü"));
        assert_eq!(r.blocked_word("kötülük yok"), None);
        assert_eq!(r.blocked_word("Aptallar gibi"), Some("aptal*"));
        assert_eq!(r.blocked_word("Iyi günler"), None);
    }

    #[test]
    fn turkish_i_and_phrases() {
        let r = rules(&["ıspanak", "boş  laf"]);
        assert_eq!(r.blocked_word("ISPANAK sevmem"), Some("ıspanak"));
        assert_eq!(r.blocked_word("bu boş laf, değil mi"), Some("boş laf"));
        assert_eq!(r.blocked_word("boş bir laf"), None);
    }

    #[test]
    fn clean_drops_blanks_and_repeats() {
        let r = rules(&[" kötü ", "KÖTÜ", "", "*"]);
        assert_eq!(r.words, vec!["kötü"]);
        assert!(Automod { max_mentions: Some(0), ..Default::default() }.clean().is_err());
    }
}
