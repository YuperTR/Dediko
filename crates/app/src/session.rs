//! Oturum durumu: uygulama açılınca sunucuya sorulur, tüm ekranlar paylaşır.

use dioxus::prelude::*;
use shared::{Me, ServerSummary};

use crate::Route;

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

/// Giriş ekranına yönlendirilmeden önceki sayfa; girişten sonra oraya dönülür
/// (ör. davet bağlantısı açıp giriş yapan kullanıcı davete geri döner).
#[derive(Clone, Copy)]
pub struct ReturnTo(pub Signal<Option<Route>>);

pub fn use_return_to() -> Signal<Option<Route>> {
    use_context::<ReturnTo>().0
}

/// Kullanıcının üye olduğu sunucular. Sunucu oluşturma, katılma, ayrılma
/// ve silmeden sonra `reload_servers` çağrılır.
// TODO(4. gün): WebSocket olaylarıyla kendiliğinden güncellenecek.
#[derive(Clone, Copy)]
pub struct Servers(pub Signal<Vec<ServerSummary>>);

pub fn use_servers() -> Signal<Vec<ServerSummary>> {
    use_context::<Servers>().0
}

pub async fn reload_servers(mut servers: Signal<Vec<ServerSummary>>) {
    if let Ok(list) = crate::api::servers().await {
        servers.set(list);
    }
}
