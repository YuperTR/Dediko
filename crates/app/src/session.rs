//! Oturum durumu: uygulama açılınca sunucuya sorulur, tüm ekranlar paylaşır.

use dioxus::prelude::*;
use shared::Me;

#[derive(Debug, Clone, PartialEq)]
pub enum Session {
    /// Sunucuya henüz soruluyor.
    Loading,
    /// Giriş yapılmamış.
    Anonymous,
    /// Giriş yapılmış.
    User(Me),
    /// Sunucuya ulaşılamadı.
    Error(String),
}

impl Session {
    pub fn me(&self) -> Option<&Me> {
        match self {
            Session::User(me) => Some(me),
            _ => None,
        }
    }
}

pub fn use_session() -> Signal<Session> {
    use_context()
}

/// Oturumu sunucudan yeniden yükler.
pub async fn refresh(mut session: Signal<Session>) {
    session.set(match crate::api::me().await {
        Ok(Some(me)) => Session::User(me),
        Ok(None) => Session::Anonymous,
        Err(e) => Session::Error(e.message),
    });
}
