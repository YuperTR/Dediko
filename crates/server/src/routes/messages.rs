//! Kanal ve sohbet (DM) mesajları.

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
        social,
    },
    error::{AppError, AppResult},
    select_messages,
};

/// Mesajların yazıldığı yer. Uç noktalardaki `{id}` ikisinden biri olabilir.
enum Place {
    Channel(ChannelRow, ServerRow),
    /// Sohbetin id'si ve üyeleri (kendisi dahil).
    Conversation(Uuid, Vec<Uuid>),
}

/// Kanalı (kullanıcı o sunucunun üyesiyse) ya da sohbeti (üyesiyse) getirir.
// TODO(10. gün): özel kanallarda rol kontrolü.
async fn place_for_user(state: &AppState, id: Uuid, user_id: Uuid) -> AppResult<Place> {
    let not_found = || AppError::not_found("Kanal bulunamadı.");
    let channel: Option<ChannelRow> = sqlx::query_as("SELECT * FROM channels WHERE id = $1")
        .bind(id)
        .fetch_optional(&state.db)
        .await?;
    if let Some(channel) = channel {
        let server = ServerRow::for_member(&state.db, channel.server_id, user_id).await.map_err(|_| not_found())?;
        return Ok(Place::Channel(channel, server));
    }
    let members = social::conversation_member_ids(&state.db, id).await?;
    if !members.contains(&user_id) {
        return Err(not_found());
    }
    Ok(Place::Conversation(id, members))
}

/// Kullanıcı buraya yazabilir mi?
async fn check_can_write(state: &AppState, place: &Place, user_id: Uuid) -> AppResult<()> {
    match place {
        Place::Channel(channel, server) => match ChannelKind::parse(&channel.kind) {
            Some(ChannelKind::Voice) => Err(AppError::bad_request("voice_channel", "Sesli kanallara mesaj yazılamaz.")),
            // TODO(10. gün): "duyuru yayınla" izni olan roller de yazabilecek.
            Some(ChannelKind::Announcement) if server.owner_id != user_id => {
                Err(AppError::forbidden("Duyuru kanalına sadece yetkililer yazabilir."))
            }
            _ => Ok(()),
        },
        // Birebir sohbet: iki taraftan biri engellediyse yazılamaz.
        Place::Conversation(_, members) => {
            if let [a, b] = members[..] {
                if social::blocked_between(&state.db, a, b).await? {
                    return Err(AppError::forbidden("Bu kişiye mesaj gönderemezsin."));
                }
            }
            Ok(())
        }
    }
}

/// `GET /api/channels/{id}/messages`: en yeniden eskiye sayfa; dönen liste eskiden yeniye sıralı.
pub async fn list(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(channel_id): Path<Uuid>,
    Query(q): Query<MessageQuery>,
) -> AppResult<Json<Vec<Message>>> {
    let place = place_for_user(&state, channel_id, auth.user.id).await?;
    let limit = q.limit.unwrap_or(MESSAGE_PAGE).clamp(1, 100);
    let mut rows: Vec<MessageRow> = sqlx::query_as(select_messages!(
        "WHERE ((m.channel_id = $1 AND NOT $4) OR (m.conversation_id = $1 AND $4))
           AND m.deleted_at IS NULL AND ($2::uuid IS NULL OR m.id < $2)
         ORDER BY m.id DESC LIMIT $3"
    ))
        .bind(channel_id)
        .bind(q.before)
        .bind(limit)
        .bind(matches!(place, Place::Conversation(..)))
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
    let place = place_for_user(&state, channel_id, auth.user.id).await?;
    check_can_write(&state, &place, auth.user.id).await?;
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

    // Sohbetin ilk mesajı mı? Öyleyse karşı tarafın listesine de eklenecek.
    let first_in_conversation = match place {
        Place::Conversation(id, _) => {
            !sqlx::query_scalar::<_, bool>("SELECT EXISTS (SELECT 1 FROM messages WHERE conversation_id = $1)")
                .bind(id)
                .fetch_one(&state.db)
                .await?
        }
        Place::Channel(..) => false,
    };
    let (channel, conversation) = match place {
        Place::Channel(..) => (Some(channel_id), None),
        Place::Conversation(..) => (None, Some(channel_id)),
    };

    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO messages (id, channel_id, conversation_id, author_id, content, nonce)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
        .bind(id)
        .bind(channel)
        .bind(conversation)
        .bind(auth.user.id)
        .bind(&content)
        .bind(req.nonce)
        .execute(&state.db)
        .await?;
    let row: MessageRow = sqlx::query_as(select_messages!("WHERE m.id = $1")).bind(id).fetch_one(&state.db).await?;
    let message = row.into_api();

    let event = ServerEvent::MessageCreated(message.clone());
    match place {
        Place::Channel(_, server) => state.hub.send_to_server(&state.db, server.id, &event).await,
        Place::Conversation(id, members) => {
            if first_in_conversation {
                for &member in &members {
                    if let Some(c) = social::conversations(&state.db, &state.hub, member, Some(id)).await?.pop() {
                        state.hub.send_to_user(member, &ServerEvent::ConversationUpdated(c));
                    }
                }
            }
            state.hub.send_to(&members, &event);
        }
    }
    Ok((StatusCode::CREATED, Json(message)))
}
