//! "Sunucu" kavramının düzenlere göre adı. Türkçe ekler sözcüğe göre değiştiği
//! için (sunucudan / topluluktan) her hali ayrı yazılır.

use super::{Ui, use_ui};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Words {
    /// sunucu
    pub base: &'static str,
    /// sunucular
    pub plural: &'static str,
    /// sunucuyu
    pub acc: &'static str,
    /// sunucuya
    pub dat: &'static str,
    /// sunucuda
    pub loc: &'static str,
    /// sunucudan
    pub abl: &'static str,
    /// sunucunun
    pub gen_: &'static str,
    /// (Rust Kulübü) sunucusu
    pub own: &'static str,
    /// (Rust Kulübü) sunucusuna
    pub own_dat: &'static str,
    /// (Rust Kulübü) sunucusundan
    pub own_abl: &'static str,
}

const SERVER: Words = Words {
    base: "sunucu",
    plural: "sunucular",
    acc: "sunucuyu",
    dat: "sunucuya",
    loc: "sunucuda",
    abl: "sunucudan",
    gen_: "sunucunun",
    own: "sunucusu",
    own_dat: "sunucusuna",
    own_abl: "sunucusundan",
};

const COMMUNITY: Words = Words {
    base: "topluluk",
    plural: "topluluklar",
    acc: "topluluğu",
    dat: "topluluğa",
    loc: "toplulukta",
    abl: "topluluktan",
    gen_: "topluluğun",
    own: "topluluğu",
    own_dat: "topluluğuna",
    own_abl: "topluluğundan",
};

const WORKSPACE: Words = Words {
    base: "çalışma alanı",
    plural: "çalışma alanları",
    acc: "çalışma alanını",
    dat: "çalışma alanına",
    loc: "çalışma alanında",
    abl: "çalışma alanından",
    gen_: "çalışma alanının",
    own: "çalışma alanı",
    own_dat: "çalışma alanına",
    own_abl: "çalışma alanından",
};

pub fn use_words() -> Words {
    match use_ui() {
        Ui::Server => SERVER,
        Ui::Chat => COMMUNITY,
        Ui::Workspace => WORKSPACE,
    }
}

/// Cümle başı için ilk harfi büyütür.
pub fn cap(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}
