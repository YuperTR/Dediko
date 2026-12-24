//! Birebir sesli ve görüntülü arama. Ses ve görüntü tarayıcılar arasında
//! doğrudan akar (WebRTC); sunucu sadece bağlantı kurulurken gereken bu
//! mesajları taşır ve hiçbirini saklamaz.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Bağlantı bilgilerinin (SDP, ICE) en büyük boyu.
pub const CALL_SIGNAL_MAX: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CallMessage {
    pub call_id: Uuid,
    /// Gönderen sekme. Aynı kişinin diğer sekmeleri kendilerini bununla ayırır.
    pub client: Uuid,
    pub signal: CallSignal,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CallSignal {
    /// Arıyor.
    Invite { video: bool },
    Accept,
    Decline,
    /// Aranan başka bir aramada.
    Busy,
    /// Kapattı ya da aramaktan vazgeçti.
    End,
    Offer { sdp: String },
    Answer { sdp: String },
    /// Bağlanılabilecek bir adres; tarayıcının verdiği JSON.
    Ice { candidate: String },
    /// Mikrofonu ve kamerası açık mı, ekranını paylaşıyor mu?
    Media {
        mic: bool,
        camera: bool,
        #[serde(default)]
        screen: bool,
        /// Kulaklığı kapalı: kimseyi duymuyor.
        #[serde(default)]
        deafened: bool,
    },
}

impl CallSignal {
    /// Aramayı kuran ya da sürdüren mesaj mı? Engellenen kişi bunları gönderemez
    /// ama açık bir aramayı kapatabilir.
    pub fn needs_permission(&self) -> bool {
        !matches!(self, CallSignal::Decline | CallSignal::Busy | CallSignal::End)
    }

    pub fn is_too_big(&self) -> bool {
        match self {
            CallSignal::Offer { sdp: s } | CallSignal::Answer { sdp: s } | CallSignal::Ice { candidate: s } => s.len() > CALL_SIGNAL_MAX,
            _ => false,
        }
    }
}

// ---------- Sesli odalar (23-24. gün) ----------
// Oda bir sesli kanal ya da grup sohbetidir; id'si kanalın ya da sohbetin id'sidir.
// Katılanlar WebSocket bağlantılarıyla (`conn`) tanınır: aynı kişi iki sekmeden
// ayrı ayrı katılamaz, bağlantı kopunca odadan çıkar. Ses ve görüntü herkesten
// herkese doğrudan akar (her ikili ayrı WebRTC bağlantısı); sunucu sadece aracılık eder.

/// Bir odada aynı anda en fazla bu kadar kişi (her ikili ayrı bağlantı açtığı için).
pub const VOICE_ROOM_MAX: usize = 8;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VoiceMember {
    pub conn: u64,
    pub user_id: Uuid,
    pub mic: bool,
    pub camera: bool,
    pub screen: bool,
    /// Kulaklığını kapattı: odadakileri duymuyor.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub deafened: bool,
    /// Yetkili odada susturdu: mikrofonunu kendisi açamaz.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub silenced: bool,
}

/// `PUT /api/voice/{room}/members/{conn}/silence`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceSilence {
    pub on: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VoiceRoom {
    pub room: Uuid,
    /// Sesli kanalın sunucusu; grup sohbetinde `None`.
    pub server_id: Option<Uuid>,
    /// Katılma sırasına göre.
    pub members: Vec<VoiceMember>,
}

/// `POST /api/voice/{room}/join`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceJoin {
    pub conn: u64,
    pub mic: bool,
    #[serde(default)]
    pub camera: bool,
}

/// `POST /api/voice/leave` ve `PUT /api/voice/media`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceMedia {
    pub conn: u64,
    #[serde(default)]
    pub mic: bool,
    #[serde(default)]
    pub camera: bool,
    #[serde(default)]
    pub screen: bool,
    #[serde(default)]
    pub deafened: bool,
}

/// `POST /api/voice/signal`: odadaki bir kişiye bağlantı bilgisi (teklif, yanıt, adres).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceSignal {
    pub conn: u64,
    pub to: u64,
    pub signal: CallSignal,
}
