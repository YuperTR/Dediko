//! Türkçe ve İngilizce. İki metin yan yana yazılır: `t!("Kaydet", "Save")`.
//! Çevirisi unutulan metin derlenmez, ayrı bir sözlük dosyası da gerekmez.

use std::sync::OnceLock;

static ENGLISH: OnceLock<fn() -> bool> = OnceLock::new();

/// Dilin nereden okunacağını belirler. Arayüz kullanıcının ayarına, sunucu
/// isteğin diline bakar. Program başlarken bir kez çağrılır.
pub fn set_source(is_english: fn() -> bool) {
    let _ = ENGLISH.set(is_english);
}

pub fn is_english() -> bool {
    ENGLISH.get().is_some_and(|f| f())
}

/// `format!` gibi: `t!("{n} mesaj", "{n} messages")`.
#[macro_export]
macro_rules! t {
    ($tr:literal, $en:literal $(, $arg:expr)* $(,)?) => {
        if $crate::i18n::is_english() { ::std::format!($en $(, $arg)*) } else { ::std::format!($tr $(, $arg)*) }
    };
}

/// İçinde değişken olmayan metin için; `&'static str` verir.
#[macro_export]
macro_rules! ts {
    ($tr:literal, $en:literal $(,)?) => {
        if $crate::i18n::is_english() { $en } else { $tr }
    };
}
