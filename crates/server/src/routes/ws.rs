//! `GET /api/ws`: gerçek zamanlı olaylar için WebSocket.

use std::{sync::Arc, time::Duration};

use axum::{
    extract::{
        State,
        ws::{Message as WsMessage, WebSocket, WebSocketUpgrade},
    },
    response::Response,
};
use futures::{SinkExt, StreamExt};
use shared::{ClientEvent, ServerEvent};
use tokio::sync::mpsc;

use crate::{AppState, auth::AuthUser, db::users::UserRow};

/// Bağlantının canlı olduğunu anlamak için ping aralığı.
const PING_EVERY: Duration = Duration::from_secs(25);

pub async fn ws(ws: WebSocketUpgrade, State(state): State<AppState>, auth: AuthUser) -> Response {
    ws.on_upgrade(move |socket| handle(socket, state, auth))
}

async fn handle(socket: WebSocket, state: AppState, auth: AuthUser) {
    let AuthUser { user, session_id } = auth;
    let (mut sink, mut stream) = socket.split();
    let (tx, mut rx) = mpsc::unbounded_channel::<Arc<str>>();

    // İlk olay: Ready. Hub'a kaydolmadan önce kuyruğa koyulur ki ilk o gitsin.
    let conn_id = state.hub.next_conn_id();
    let ready = serde_json::to_string(&ServerEvent::Ready { me: user.to_me(), conn: conn_id }).unwrap_or_default();
    let _ = tx.send(ready.into());
    let first = state.hub.register(conn_id, user.id, session_id, tx);
    tracing::debug!(user = %user.username, conn_id, "WebSocket bağlandı");
    if first {
        broadcast_presence(&state, &user).await;
    }

    // Giden mesajlar ve ping ayrı bir görevde.
    let mut writer = tokio::spawn(async move {
        let mut ping = tokio::time::interval(PING_EVERY);
        loop {
            tokio::select! {
                msg = rx.recv() => match msg {
                    Some(json) => if sink.send(WsMessage::Text(json.as_ref().into())).await.is_err() { break },
                    None => break,
                },
                _ = ping.tick() => if sink.send(WsMessage::Ping(Default::default())).await.is_err() { break },
            }
        }
    });

    // Gelen mesajlar. Yazma görevi biterse (bağlantı koptu) okumayı da bırak.
    loop {
        tokio::select! {
            msg = stream.next() => match msg {
                Some(Ok(WsMessage::Text(text))) => match serde_json::from_str::<ClientEvent>(&text) {
                    Ok(ClientEvent::Ping) => {}
                    Err(e) => tracing::debug!("anlaşılmayan istemci mesajı: {e}"),
                },
                Some(Ok(WsMessage::Close(_))) | None | Some(Err(_)) => break,
                Some(Ok(_)) => {}
            },
            _ = &mut writer => break,
        }
    }
    writer.abort();

    let last = state.hub.unregister(user.id, conn_id);
    super::voice::disconnected(&state, user.id, conn_id).await;
    tracing::debug!(user = %user.username, conn_id, "WebSocket kapandı");
    if last {
        // Durumu güncel haliyle yayınla (bu arada değişmiş olabilir).
        if let Ok(Some(user)) = UserRow::find(&state.db, user.id).await {
            broadcast_presence(&state, &user).await;
        }
    }
}

/// Kullanıcının başkalarına görünen durumunu ilgili herkese bildirir.
pub async fn broadcast_presence(state: &AppState, user: &UserRow) {
    let event = ServerEvent::PresenceUpdated {
        user_id: user.id,
        presence: user.presence(&state.hub),
        custom_status: user.custom_status.clone(),
    };
    state.hub.send_to_related(&state.db, user.id, &event).await;
}
