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
