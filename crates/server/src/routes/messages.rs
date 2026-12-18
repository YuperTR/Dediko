//! Kanal mesajları.

use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use shared::{ChannelKind, MESSAGE_PAGE, Message, MessageQuery, SendMessage, ServerEvent, clean_message};
use uuid::Uuid;

use crate::{
    AppState,
    auth::AuthUser,
    db::{
        messages::MessageRow,
        servers::{ChannelRow, ServerRow},
    },
    error::{AppError, AppResult},
    select_messages,
};

/// Kanalı, kullanıcı o sunucunun üyesiyse getirir.
// TODO(10. gün): özel kanallarda rol kontrolü.
async fn channel_for_member(state: &AppState, channel_id: Uuid, user_id: Uuid) -> AppResult<(ChannelRow, ServerRow)> {
    let channel: ChannelRow = sqlx::query_as("SELECT * FROM channels WHERE id = $1")
        .bind(channel_id)
        .fetch_optional(&state.db)
        .await?
        .ok_or_else(|| AppError::not_found("Kanal bulunamadı."))?;
    let server = ServerRow::for_member(&state.db, channel.server_id, user_id)
        .await
        .map_err(|_| AppError::not_found("Kanal bulunamadı."))?;
    Ok((channel, server))
}

/// `GET /api/channels/{id}/messages`: en yeniden eskiye sayfa; dönen liste eskiden yeniye sıralı.
pub async fn list(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(channel_id): Path<Uuid>,
    Query(q): Query<MessageQuery>,
) -> AppResult<Json<Vec<Message>>> {
    channel_for_member(&state, channel_id, auth.user.id).await?;
    let limit = q.limit.unwrap_or(MESSAGE_PAGE).clamp(1, 100);
    let mut rows: Vec<MessageRow> = sqlx::query_as(select_messages!(
        "WHERE m.channel_id = $1 AND m.deleted_at IS NULL AND ($2::uuid IS NULL OR m.id < $2)
         ORDER BY m.id DESC LIMIT $3"
    ))
        .bind(channel_id)
        .bind(q.before)
        .bind(limit)
        .fetch_all(&state.db)
        .await?;
    rows.reverse();
    Ok(Json(rows.into_iter().map(MessageRow::into_api).collect()))
}

/// `POST /api/channels/{id}/messages`
pub async fn send(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(channel_id): Path<Uuid>,
    Json(req): Json<SendMessage>,
) -> AppResult<(StatusCode, Json<Message>)> {
    let (channel, server) = channel_for_member(&state, channel_id, auth.user.id).await?;
    match ChannelKind::parse(&channel.kind) {
        Some(ChannelKind::Voice) => {
            return Err(AppError::bad_request("voice_channel", "Sesli kanallara mesaj yazılamaz."));
        }
        // TODO(10. gün): "duyuru yayınla" izni olan roller de yazabilecek.
        Some(ChannelKind::Announcement) if server.owner_id != auth.user.id => {
            return Err(AppError::forbidden("Duyuru kanalına sadece yetkililer yazabilir."));
        }
        _ => {}
    }
    let content = clean_message(&req.content).map_err(|m| AppError::bad_request("invalid_message", m))?;

    // Aynı nonce ile daha önce kaydedilmişse onu döndür (tekrar deneme).
    if let Some(nonce) = req.nonce {
        let existing: Option<MessageRow> = sqlx::query_as(select_messages!("WHERE m.author_id = $1 AND m.nonce = $2"))
            .bind(auth.user.id)
            .bind(nonce)
            .fetch_optional(&state.db)
            .await?;
        if let Some(row) = existing {
            return Ok((StatusCode::OK, Json(row.into_api())));
        }
    }

    let id = Uuid::now_v7();
    sqlx::query("INSERT INTO messages (id, channel_id, author_id, content, nonce) VALUES ($1, $2, $3, $4, $5)")
        .bind(id)
        .bind(channel_id)
        .bind(auth.user.id)
        .bind(&content)
        .bind(req.nonce)
        .execute(&state.db)
        .await?;
    let row: MessageRow = sqlx::query_as(select_messages!("WHERE m.id = $1")).bind(id).fetch_one(&state.db).await?;
    let message = row.into_api();

    state
        .hub
        .send_to_server(&state.db, server.id, &ServerEvent::MessageCreated(message.clone()))
        .await;
    Ok((StatusCode::CREATED, Json(message)))
}
