//! Sunucuyla WebSocket bağlantısı: olayları alır, store'a uygular,
//! koparsa artan aralıklarla yeniden bağlanır.

use dioxus::prelude::*;

use crate::store::Store;
#[cfg(target_arch = "wasm32")]
use crate::store::Connection;

/// Giriş yapılmışken çalışır. Bileşen kapanınca (çıkış) görev iptal edilir
/// ve bağlantı kapatılır.
pub fn use_realtime(store: Store) {
    use_future(move || run(store));
}

#[cfg(target_arch = "wasm32")]
async fn run(mut store: Store) {
    use futures::StreamExt;
    use gloo_net::websocket::{Message, futures::WebSocket};
    use gloo_timers::future::sleep;
    use std::time::Duration;

    /// Bırakıldığında bağlantıyı kapatır (gloo-net kendisi kapatmıyor).
    struct Socket(Option<WebSocket>);
    impl Drop for Socket {
        fn drop(&mut self) {
            if let Some(ws) = self.0.take() {
                let _ = ws.close(Some(1000), None);
            }
        }
    }

    let url = format!("{}/api/ws", crate::api::API_BASE.replacen("http", "ws", 1));
    let mut delay = Duration::from_millis(500);
    loop {
        if let Ok(ws) = WebSocket::open(&url) {
            let mut socket = Socket(Some(ws));
            while let Some(msg) = socket.0.as_mut().unwrap().next().await {
                match msg {
                    Ok(Message::Text(text)) => match serde_json::from_str(&text) {
                        Ok(event) => {
                            store.apply(event);
                            delay = Duration::from_millis(500);
                        }
                        Err(e) => tracing_log(&format!("anlaşılmayan olay: {e}")),
                    },
                    Ok(Message::Bytes(_)) => {}
                    Err(_) => break,
                }
            }
        }
        // Bağlantı koptu. Oturum kapatıldıysa (başka sekmede çıkış yapıldı ya da
        // süresi doldu) yeniden denemek yerine giriş ekranına dön.
        if let Ok(None) = crate::api::me().await {
            store.clear();
            let mut session = store.session;
            session.set(crate::session::Session::Anonymous);
            return;
        }
        store.connection.set(Connection::Reconnecting);
        sleep(delay).await;
        delay = (delay * 2).min(Duration::from_secs(10));
    }
}

#[cfg(target_arch = "wasm32")]
fn tracing_log(msg: &str) {
    dioxus::logger::tracing::warn!("{msg}");
}

/// Masaüstü ve mobil (2. dönem): tokio-tungstenite ile yazılacak.
#[cfg(not(target_arch = "wasm32"))]
async fn run(_store: Store) {}
