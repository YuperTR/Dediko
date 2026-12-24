//! Mesajlar.

use crate::{t, ts};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{markdown, role_handle};

pub const MESSAGE_MAX: usize = 4000;
/// Bir seferde yüklenen en fazla mesaj sayısı.
pub const MESSAGE_PAGE: i64 = 50;
/// Bir mesajın çevresi yüklenirken ondan önce ve sonra gelen mesaj sayısı.
pub const AROUND_PAGE: i64 = 25;
pub const SEARCH_PAGE: i64 = 25;
pub const PINS_MAX: i64 = 50;
pub const FORWARD_MAX: usize = 5;
pub const POLL_QUESTION_MAX: usize = 300;
pub const POLL_OPTION_MAX: usize = 100;
pub const POLL_OPTIONS: std::ops::RangeInclusive<usize> = 2..=10;
pub const PREVIEWS_PER_MESSAGE: usize = 3;
/// Dizi özetinde gösterilen kişi sayısı.
pub const THREAD_PEOPLE: usize = 3;
pub const ATTACHMENT_MAX_BYTES: usize = 25 * 1024 * 1024;
pub const ATTACHMENTS_PER_MESSAGE: usize = 10;
/// Bir mesajdaki en fazla farklı tepki emojisi.
pub const REACTIONS_PER_MESSAGE: usize = 20;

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
        crate::user::shown_name(&self.username, self.display_name.as_deref())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Message {
    /// UUID v7: zamana göre sıralanır, sayfalamada imleç olarak kullanılır.
    pub id: Uuid,
    /// Kanalın ya da sohbetin (DM) id'si.
    pub channel_id: Uuid,
    /// Mesaj bir sunucu kanalındaysa o sunucu; DM'de `None`.
    pub server_id: Option<Uuid>,
    pub author: MessageAuthor,
    /// Markdown metni. Sadece dosya gönderildiyse boş olabilir.
    pub content: String,
    pub reply: Option<Reply>,
    /// Anılan kişiler; yanıtlanan mesajın yazarı da dahil.
    pub mentions: Vec<MessageAuthor>,
    pub mentions_everyone: bool,
    pub mention_roles: Vec<RoleMention>,
    pub attachments: Vec<Attachment>,
    pub reactions: Vec<Reaction>,
    pub pinned: bool,
    /// Başka bir yerden iletildi.
    pub forwarded: bool,
    /// Doluysa `content` anketin sorusudur.
    pub poll: Option<Poll>,
    /// Mesajdaki bağlantıların önizlemeleri; gönderildikten birkaç saniye sonra gelir.
    pub previews: Vec<LinkPreview>,
    /// Hazır çıkartma (`STICKERS`'taki ad); doluysa metin boştur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sticker: Option<String>,
    /// Doluysa mesaj bir yanıt dizisinde: dizinin başladığı mesaj.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_id: Option<Uuid>,
    /// Bu mesajın altındaki yanıt dizisi.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread: Option<ThreadSummary>,
    /// Silinmiş ama altında yanıt dizisi olduğu için yeri duran mesaj.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub deleted: bool,
    pub edited_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

impl Message {
    /// Bu kişi anıldı mı? Kendi mesajındaki @herkes kendisini anmaz.
    pub fn mentions(&self, user: Uuid) -> bool {
        self.author.id != user
            && (self.mentions_everyone
                || self.mentions.iter().any(|u| u.id == user)
                || self.mention_roles.iter().any(|r| r.members.contains(&user)))
    }

    /// Silindikten sonra altındaki dizi için yerinde duran hali.
    pub fn into_deleted(self) -> Self {
        Message {
            content: String::new(),
            reply: None,
            mentions: vec![],
            mentions_everyone: false,
            mention_roles: vec![],
            attachments: vec![],
            reactions: vec![],
            pinned: false,
            poll: None,
            previews: vec![],
            sticker: None,
            deleted: true,
            ..self
        }
    }

    /// Metindeki "@ad"ın gösterilecek hali: kişinin ya da rolün adı.
    pub fn mention_name(&self, name: &str) -> Option<&str> {
        let person = self.mentions.iter().find(|u| u.username.eq_ignore_ascii_case(name)).map(MessageAuthor::name);
        person.or_else(|| self.mention_roles.iter().find(|r| r.is(name)).map(|r| r.name.as_str()))
    }

    /// Listelerde görünen tek satırlık özet.
    pub fn summary(&self) -> String {
        let text = markdown::plain_with(&self.content, 120, |n| self.mention_name(n));
        if let Some(s) = self.sticker.as_deref().and_then(crate::Sticker::find) {
            return s.label();
        }
        match self.attachments.first() {
            _ if self.poll.is_some() => format!("📊 {text}"),
            Some(a) if text.is_empty() => a.label(),
            _ => text,
        }
    }
}

/// Bir mesajın altındaki yanıt dizisinin özeti.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThreadSummary {
    pub count: i64,
    pub last_id: Uuid,
    pub last_at: DateTime<Utc>,
    /// Son yazanlar, en yenisi önce; en fazla `THREAD_PEOPLE`.
    pub people: Vec<MessageAuthor>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Poll {
    pub options: Vec<PollOption>,
    /// Birden fazla seçenek işaretlenebilir.
    pub multiple: bool,
    /// None: süresiz
    pub closes_at: Option<DateTime<Utc>>,
}

impl Poll {
    pub fn is_closed(&self, now: DateTime<Utc>) -> bool {
        self.closes_at.is_some_and(|t| t <= now)
    }

    /// Oy veren kişi sayısı (birden fazla seçenek işaretleyen bir kez sayılır).
    pub fn voters(&self) -> usize {
        self.options.iter().flat_map(|o| &o.votes).collect::<std::collections::HashSet<_>>().len()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PollOption {
    pub text: String,
    pub votes: Vec<Uuid>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreatePoll {
    pub options: Vec<String>,
    #[serde(default)]
    pub multiple: bool,
    /// None: süresiz
    #[serde(default)]
    pub hours: Option<i64>,
}

/// `PUT /api/messages/{id}/vote`: seçtiğim seçeneklerin sırası; boş liste oyu geri alır.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Vote {
    pub options: Vec<i32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LinkPreview {
    pub url: String,
    pub title: String,
    pub description: Option<String>,
    pub site_name: Option<String>,
    /// Sunucuda saklanan kopya; resmi gören kişi karşı siteye bağlanmaz.
    pub image_url: Option<String>,
}

/// `GET /api/channels/{id}/reads`: sohbettekilerin son okuduğu mesajlar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReadReceipt {
    pub user_id: Uuid,
    pub message_id: Uuid,
}

/// `POST /api/messages/{id}/forward`: kanal ya da sohbet id'leri.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForwardMessage {
    pub to: Vec<Uuid>,
}

/// `GET /api/search`. Verilen koşulların hepsi aranır.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SearchQuery {
    #[serde(default)]
    pub q: String,
    /// Sadece bu kanal ya da sohbet.
    pub place: Option<Uuid>,
    /// Sadece bu sunucunun kanalları.
    pub server: Option<Uuid>,
    pub author: Option<Uuid>,
    pub after: Option<DateTime<Utc>>,
    pub before: Option<DateTime<Utc>>,
    /// Sadece dosyalı mesajlar.
    #[serde(default)]
    pub files: bool,
    /// Bu mesajdan daha eskiler (sonraki sayfa).
    pub cursor: Option<Uuid>,
}

/// Mesajda anılan rol.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoleMention {
    pub id: Uuid,
    pub name: String,
    pub color: Option<String>,
    /// Role sahip kişiler: kimin anıldığını anlamak için.
    pub members: Vec<Uuid>,
}

impl RoleMention {
    pub fn is(&self, mention: &str) -> bool {
        role_handle(&self.name) == role_handle(mention)
    }
}

/// Yanıtlanan mesajın kısa hali.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Reply {
    pub id: Uuid,
    /// `None`: mesaj silinmiş.
    pub author: Option<MessageAuthor>,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Reaction {
    pub emoji: String,
    /// Bu tepkiyi verenler, veriş sırasıyla.
    pub users: Vec<Uuid>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Attachment {
    pub id: Uuid,
    pub name: String,
    pub content_type: String,
    pub size: i64,
    /// Sadece resimlerde; yüklenirken yer ayırmak için.
    pub width: Option<i32>,
    pub height: Option<i32>,
    /// Sadece uygulamada kaydedilen sesli mesajlarda.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice: Option<VoiceNote>,
}

/// Sesli mesajın en uzun süresi (ms).
pub const VOICE_MAX_MS: i32 = 10 * 60 * 1000;
/// Dalga biçimindeki çubuk sayısı.
pub const VOICE_BARS: usize = 48;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VoiceNote {
    pub ms: i32,
    /// Her karakter bir çubuk: `0` sessiz, `f` en yüksek.
    pub wave: String,
}

impl VoiceNote {
    pub fn is_valid(&self) -> bool {
        (1..=VOICE_MAX_MS).contains(&self.ms) && self.wave.len() == VOICE_BARS && self.wave.chars().all(|c| c.is_ascii_hexdigit())
    }

    /// Çubukların boyu, 0 ile 1 arası.
    pub fn bars(&self) -> Vec<f64> {
        self.wave.chars().map(|c| c.to_digit(16).unwrap_or(0) as f64 / 15.0).collect()
    }
}

/// 75 → "1:15"
pub fn clock(seconds: i64) -> String {
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AttachmentKind {
    Voice,
    Image,
    Video,
    Audio,
    File,
}

impl Attachment {
    pub fn kind(&self) -> AttachmentKind {
        match self.content_type.split('/').next() {
            Some("audio") if self.voice.is_some() => AttachmentKind::Voice,
            Some("image") => AttachmentKind::Image,
            Some("video") => AttachmentKind::Video,
            Some("audio") => AttachmentKind::Audio,
            _ => AttachmentKind::File,
        }
    }

    /// Metni olmayan mesajların listelerdeki adı.
    pub fn label(&self) -> String {
        match self.kind() {
            AttachmentKind::Voice => t!("🎤 Sesli mesaj ({})", "🎤 Voice message ({})", clock(self.voice.as_ref().map_or(0, |v| v.ms as i64 / 1000))),
            AttachmentKind::Image => ts!("📷 Fotoğraf", "📷 Photo").into(),
            AttachmentKind::Video => ts!("🎬 Video", "🎬 Video").into(),
            AttachmentKind::Audio => ts!("🎵 Ses", "🎵 Audio").into(),
            AttachmentKind::File => format!("📎 {}", self.name),
        }
    }
}

/// Bir kanaldaki, sohbetteki ya da takip edilen dizideki okunmamış mesajlar. Hepsi okunmuşsa kayıt olmaz.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Unread {
    pub channel_id: Uuid,
    /// Yanıt dizisiyse ilk mesajı.
    pub thread: Option<Uuid>,
    pub server_id: Option<Uuid>,
    pub count: i64,
    /// Bunların kaçında anıldım.
    pub mentions: i64,
    pub first_id: Uuid,
    pub last_id: Uuid,
}

impl Unread {
    /// Aynı yerin kaydını bulmak için: dizi ya da kanal.
    pub fn key(&self) -> Uuid {
        self.thread.unwrap_or(self.channel_id)
    }
}

/// `POST /api/channels/{id}/typing?thread=...`
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TypingQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread: Option<Uuid>,
}

/// `GET /api/threads/{ilk mesaj}`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThreadState {
    /// Yeni yanıtlar bana okunmamış sayılıyor ve bildiriliyor mu?
    pub following: bool,
}

/// `PUT /api/channels/{id}/read`: bu mesaja kadar (dahil) okundu.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarkRead {
    pub message_id: Uuid,
    /// Yanıt dizisi okunduysa ilk mesajı.
    #[serde(default)]
    pub thread: Option<Uuid>,
}

/// `PATCH /api/messages/{id}`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EditMessage {
    pub content: String,
}

/// `POST /api/attachments?name=...`; dosyanın kendisi istek gövdesidir.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UploadQuery {
    pub name: String,
    /// Sesli mesajda süre ve dalga biçimi (`VoiceNote`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice_ms: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice_wave: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SendMessage {
    pub content: String,
    /// İstemcinin ürettiği geçici kimlik. Aynı mesaj iki kez gönderilirse
    /// (ör. ağ hatasından sonra tekrar deneme) sunucu ikincisini kaydetmez.
    #[serde(default)]
    pub nonce: Option<Uuid>,
    /// Yanıtlanan mesaj; aynı kanalda (ve aynı dizide) olmalı.
    #[serde(default)]
    pub reply_to: Option<Uuid>,
    /// Bu mesajın altındaki yanıt dizisine yazılır.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread: Option<Uuid>,
    /// Önceden yüklenmiş dosyalar.
    #[serde(default)]
    pub attachments: Vec<Uuid>,
    /// Anket; `content` sorusu olur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub poll: Option<CreatePoll>,
    /// Hazır çıkartma; metin, dosya ve anketle birlikte gönderilemez.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sticker: Option<String>,
}

/// `GET /api/channels/{id}/messages?before=...&limit=...`
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MessageQuery {
    /// Bu mesajdan daha eskiler. Yoksa en yeniler.
    pub before: Option<Uuid>,
    /// Bu mesajdan daha yeniler.
    #[serde(default)]
    pub after: Option<Uuid>,
    /// Bu mesaj ve çevresi (`AROUND_PAGE` önce, `AROUND_PAGE` sonra).
    #[serde(default)]
    pub around: Option<Uuid>,
    /// Kanal yerine bu mesajın altındaki dizi; dizinin ilk mesajı da listededir.
    #[serde(default)]
    pub thread: Option<Uuid>,
    pub limit: Option<i64>,
}

/// Tepki olarak kullanılabilecek tek bir emoji mi? Harf ve boşluk kabul edilmez.
pub fn is_reaction_emoji(s: &str) -> bool {
    (1..=12).contains(&s.chars().count()) && s.chars().all(|c| c >= '\u{200D}' && !c.is_alphanumeric() && !c.is_whitespace())
}

/// Mesaj içeriğini temizler ve kontrol eder. Dosyalı mesajın metni boş olabilir.
pub fn clean_message(content: &str, has_files: bool) -> Result<String, &'static str> {
    // Sondaki boşluklar ve satırlar atılır, baştaki girinti korunur (kod blokları için).
    let content = content.trim_end().trim_start_matches(['\n', '\r']).to_string();
    if content.trim().is_empty() {
        if has_files {
            return Ok(String::new());
        }
        return Err(ts!("Boş mesaj gönderilemez.", "You can't send an empty message."));
    }
    if content.chars().count() > MESSAGE_MAX {
        return Err(ts!("Mesaj en fazla 4000 karakter olabilir.", "Messages can be at most 4000 characters."));
    }
    Ok(content)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleaning() {
        assert_eq!(clean_message("  merhaba  \n\n", false).unwrap(), "  merhaba");
        assert_eq!(clean_message("\n\nkod\n  girinti", false).unwrap(), "kod\n  girinti");
        assert!(clean_message(" \n ", false).is_err());
        assert!(clean_message(&"a".repeat(4001), false).is_err());
        assert_eq!(clean_message(" ", true).unwrap(), "");
    }

    #[test]
    fn reaction_emoji() {
        for s in ["👍", "❤️", "👨‍👩‍👧‍👦", "🇹🇷", "👍🏽"] {
            assert!(is_reaction_emoji(s), "{s}");
        }
        for s in ["", "a", "ş", "1", "👍 👍", "<b>", "漢"] {
            assert!(!is_reaction_emoji(s), "{s}");
        }
    }
}
