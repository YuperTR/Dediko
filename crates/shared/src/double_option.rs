//! `Option<Option<T>>` alanlarını JSON'da ayırt etmek için:
//! alan yok → `None` (değiştirme), `null` → `Some(None)` (temizle), değer → `Some(Some(v))`.
//! Alanda `#[serde(default, with = "crate::double_option")]` ile kullanılır.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

pub fn serialize<T: Serialize, S: Serializer>(value: &Option<Option<T>>, s: S) -> Result<S::Ok, S::Error> {
    match value {
        Some(inner) => inner.serialize(s),
        None => s.serialize_none(),
    }
}

pub fn deserialize<'de, T: Deserialize<'de>, D: Deserializer<'de>>(d: D) -> Result<Option<Option<T>>, D::Error> {
    Option::<T>::deserialize(d).map(Some)
}
