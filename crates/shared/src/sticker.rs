//! Hazır çıkartmalar. Görselleri arayüzde `assets/stickers/<id>.svg`; sunucu sadece adı doğrular.

use crate::ts;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sticker {
    pub id: &'static str,
    tr: &'static str,
    en: &'static str,
}

impl Sticker {
    /// Görme engelliler ve listeler için adı.
    pub fn name(&self) -> &'static str {
        if crate::i18n::is_english() { self.en } else { self.tr }
    }

    pub fn find(id: &str) -> Option<&'static Sticker> {
        STICKERS.iter().find(|s| s.id == id)
    }

    /// Listelerde mesajın yerine görünen özet.
    pub fn label(&self) -> String {
        format!("{} {}", ts!("Çıkartma:", "Sticker:"), self.name())
    }
}

const fn s(id: &'static str, tr: &'static str, en: &'static str) -> Sticker {
    Sticker { id, tr, en }
}

pub const STICKERS: &[Sticker] = &[
    s("selam", "Selam", "Hi"),
    s("haha", "Kahkaha", "Laughing"),
    s("kalp", "Kalp", "Heart"),
    s("tamam", "Tamam", "Okay"),
    s("tebrikler", "Tebrikler", "Congrats"),
    s("sasirdim", "Şaşkın", "Surprised"),
    s("uzgun", "Üzgün", "Sad"),
    s("kizgin", "Kızgın", "Angry"),
    s("dusunuyorum", "Düşünüyor", "Thinking"),
    s("uykulu", "Uykulu", "Sleepy"),
    s("kahve", "Kahve", "Coffee"),
    s("tesekkurler", "Teşekkürler", "Thanks"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_found() {
        for (i, s) in STICKERS.iter().enumerate() {
            assert_eq!(Sticker::find(s.id), Some(s));
            assert!(STICKERS[..i].iter().all(|o| o.id != s.id));
        }
        assert!(Sticker::find("yok").is_none());
    }
}
