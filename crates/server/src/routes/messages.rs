//! Kanal ve sohbet (DM) mesajları.

use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use shared::{
    ATTACHMENTS_PER_MESSAGE, ChannelKind, EditMessage, MESSAGE_PAGE, MarkRead, Message, MessageQuery, REACTIONS_PER_MESSAGE,
    Reaction, SendMessage, ServerEvent, Unread, clean_message, is_reaction_emoji, markdown,
};
use uuid::Uuid;

use crate::{
    AppState,
    auth::AuthUser,
    db::{
        messages::{self, MessageRow},
        servers::{ChannelRow, ServerRow},
        social,
    },
    error::{AppError, AppResult},
    select_messages, uploads,
};

/// Mesajların yazıldığı yer. Uç noktalardaki `{id}` ikisinden biri olabilir.
pub enum Place {
    Channel(ChannelRow, ServerRow),
    /// Sohbetin id'si ve üyeleri (kendisi dahil).
    Conversation(Uuid, Vec<Uuid>),
}

impl Place {
    fn id(&self) -> Uuid {
        match self {
            Place::Channel(c, _) => c.id,
            Place::Conversation(id, _) => *id,
        }
    }

    /// Buradaki mesajları gören herkese gönderir.
    async fn broadcast(&self, state: &AppState, event: &ServerEvent) {
        match self {
            Place::Channel(_, server) => state.hub.send_to_server(&state.db, server.id, event).await,
            Place::Conversation(_, members) => state.hub.send_to(members, event),
        }
    }
}

/// Kanalı (kullanıcı o sunucunun üyesiyse) ya da sohbeti (üyesiyse) getirir.
// TODO(10. gün): özel kanallarda rol kontrolü.
pub async fn place_for_user(state: &AppState, id: Uuid, user_id: Uuid) -> AppResult<Place> {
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
        Place::Conversation(..) => check_not_blocked(state, place).await,
    }
}

/// Birebir sohbette iki taraftan biri engellediyse yazılamaz, tepki verilemez.
async fn check_not_blocked(state: &AppState, place: &Place) -> AppResult<()> {
    if let Place::Conversation(_, members) = place {
        if let [a, b] = members[..] {
            if social::blocked_between(&state.db, a, b).await? {
                return Err(AppError::forbidden("Bu kişiye mesaj gönderemezsin."));
            }
        }
    }
    Ok(())
}

/// Mesajı ve bulunduğu yeri getirir. Göremeyen kişi için de 404.
async fn message_for_user(state: &AppState, id: Uuid, user_id: Uuid) -> AppResult<(MessageRow, Place)> {
    let not_found = || AppError::not_found("Mesaj bulunamadı.");
    let row = messages::find_row(&state.db, id).await?.ok_or_else(not_found)?;
    let place = place_for_user(state, row.channel_id, user_id).await.map_err(|_| not_found())?;
    Ok((row, place))
}

async fn load_one(state: &AppState, id: Uuid) -> AppResult<Message> {
    let row = messages::find_row(&state.db, id).await?.ok_or_else(|| AppError::not_found("Mesaj bulunamadı."))?;
    messages::load(&state.db, vec![row]).await?.pop().ok_or_else(|| AppError::internal("mesaj yüklenemedi"))
}

/// Metinde anılan üyeler ve @herkes. Burada olmayan kişilerin adı düz metin kalır.
// TODO(10. gün): @rol ve "@herkes kullan" izni.
async fn resolve_mentions(state: &AppState, place: &Place, content: &str) -> AppResult<(Vec<Uuid>, bool)> {
    let (names, everyone) = markdown::mentions(content);
    if names.is_empty() {
        return Ok((vec![], everyone));
    }
    let query = match place {
        Place::Channel(..) => {
            "SELECT u.id FROM users u JOIN server_members x ON x.user_id = u.id
             WHERE x.server_id = $1 AND lower(u.username) = ANY($2)"
        }
        Place::Conversation(..) => {
            "SELECT u.id FROM users u JOIN conversation_members x ON x.user_id = u.id
             WHERE x.conversation_id = $1 AND lower(u.username) = ANY($2)"
        }
    };
    let scope = match place {
        Place::Channel(_, server) => server.id,
        Place::Conversation(id, _) => *id,
    };
    let ids = sqlx::query_scalar(query).bind(scope).bind(names).fetch_all(&state.db).await?;
    Ok((ids, everyone))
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
    Ok(Json(messages::load(&state.db, rows).await?))
}

/// `POST /api/channels/{id}/messages`
pub async fn send(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(channel_id): Path<Uuid>,
    Json(req): Json<SendMessage>,
) -> AppResult<(StatusCode, Json<Message>)> {
    let me = auth.user.id;
    let place = place_for_user(&state, channel_id, me).await?;
    check_can_write(&state, &place, me).await?;
    let content = clean_message(&req.content, !req.attachments.is_empty()).map_err(|m| AppError::bad_request("invalid_message", m))?;
    if req.attachments.len() > ATTACHMENTS_PER_MESSAGE {
        return Err(AppError::bad_request("too_many_files", format!("Bir mesaja en fazla {ATTACHMENTS_PER_MESSAGE} dosya eklenebilir.")));
    }

    // Aynı nonce ile daha önce kaydedilmişse onu döndür (tekrar deneme).
    if let Some(nonce) = req.nonce {
        let existing: Option<Uuid> = sqlx::query_scalar("SELECT id FROM messages WHERE author_id = $1 AND nonce = $2")
            .bind(me)
            .bind(nonce)
            .fetch_optional(&state.db)
            .await?;
        if let Some(id) = existing {
            return Ok((StatusCode::OK, Json(load_one(&state, id).await?)));
        }
    }

    let (mut mentions, everyone) = resolve_mentions(&state, &place, &content).await?;
    if let Some(reply_to) = req.reply_to {
        let target = messages::find_row(&state.db, reply_to)
            .await?
            .filter(|r| r.channel_id == channel_id)
            .ok_or_else(|| AppError::bad_request("reply_not_found", "Yanıtladığın mesaj silinmiş."))?;
        if target.author_id != me && !mentions.contains(&target.author_id) {
            mentions.push(target.author_id);
        }
    }

    // Sohbetin ilk mesajı mı? Öyleyse karşı tarafın listesine de eklenecek.
    let (channel, conversation, first_in_conversation) = match place {
        Place::Channel(..) => (Some(channel_id), None, false),
        Place::Conversation(id, _) => {
            let any: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM messages WHERE conversation_id = $1)")
                .bind(id)
                .fetch_one(&state.db)
                .await?;
            (None, Some(id), !any)
        }
    };

    let id = Uuid::now_v7();
    let mut tx = state.db.begin().await?;
    sqlx::query(
        "INSERT INTO messages (id, channel_id, conversation_id, author_id, content, nonce, reply_to, mentions, mentions_everyone)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
    )
    .bind(id)
    .bind(channel)
    .bind(conversation)
    .bind(me)
    .bind(&content)
    .bind(req.nonce)
    .bind(req.reply_to)
    .bind(&mentions)
    .bind(everyone)
    .execute(&mut *tx)
    .await?;
    if !req.attachments.is_empty() {
        // Sadece kendi yüklediği ve henüz kullanılmamış dosyalar.
        let claimed = sqlx::query(
            "UPDATE attachments SET message_id = $1, position = array_position($2, id)
             WHERE id = ANY($2) AND uploader_id = $3 AND message_id IS NULL",
        )
        .bind(id)
        .bind(&req.attachments)
        .bind(me)
        .execute(&mut *tx)
        .await?;
        if claimed.rows_affected() != req.attachments.len() as u64 {
            return Err(AppError::bad_request("file_not_found", "Dosya bulunamadı. Yeniden yüklemeyi dene."));
        }
    }
    tx.commit().await?;
    // Yazan kişi, yazdığı yeri okumuş demektir.
    messages::mark_read(&state.db, me, channel_id, id).await?;
    let message = load_one(&state, id).await?;

    if let (true, Place::Conversation(id, members)) = (first_in_conversation, &place) {
        send_conversation(&state, *id, members).await?;
    }
    place.broadcast(&state, &ServerEvent::MessageCreated(message.clone())).await;
    Ok((StatusCode::CREATED, Json(message)))
}

/// Sohbetin son halini her üyeye kendi gözünden gönderir.
async fn send_conversation(state: &AppState, id: Uuid, members: &[Uuid]) -> AppResult<()> {
    for &member in members {
        if let Some(c) = social::conversations(&state.db, &state.hub, member, Some(id)).await?.pop() {
            state.hub.send_to_user(member, &ServerEvent::ConversationUpdated(c));
        }
    }
    Ok(())
}

/// `PATCH /api/messages/{id}`: sadece yazarı düzenleyebilir.
pub async fn edit(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<EditMessage>,
) -> AppResult<Json<Message>> {
    let (row, place) = message_for_user(&state, id, auth.user.id).await?;
    if row.author_id != auth.user.id {
        return Err(AppError::forbidden("Sadece kendi mesajını düzenleyebilirsin."));
    }
    check_can_write(&state, &place, auth.user.id).await?;
    let has_files: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM attachments WHERE message_id = $1)")
        .bind(id)
        .fetch_one(&state.db)
        .await?;
    let content = clean_message(&req.content, has_files).map_err(|m| AppError::bad_request("invalid_message", m))?;
    if content == row.content {
        return Ok(Json(load_one(&state, id).await?));
    }
    let (mentions, everyone) = resolve_mentions(&state, &place, &content).await?;
    // Yanıtlanan mesajın yazarı anılmış sayılmaya devam eder.
    sqlx::query(
        "UPDATE messages SET content = $2, mentions_everyone = $4, edited_at = now(),
            mentions = ARRAY(
                SELECT DISTINCT x FROM unnest($3 || ARRAY(
                    SELECT r.author_id FROM messages r WHERE r.id = messages.reply_to AND r.author_id <> messages.author_id)) x)
         WHERE id = $1 AND deleted_at IS NULL",
    )
    .bind(id)
    .bind(&content)
    .bind(&mentions)
    .bind(everyone)
    .execute(&state.db)
    .await?;
    let message = load_one(&state, id).await?;
    place.broadcast(&state, &ServerEvent::MessageUpdated(message.clone())).await;
    Ok(Json(message))
}

/// `DELETE /api/messages/{id}`: yazarı ya da sunucunun sahibi silebilir. İçerik ve
/// dosyalar gerçekten silinir; satır, yanıtlarda "silinmiş mesaj" diyebilmek için kalır.
pub async fn delete(State(state): State<AppState>, auth: AuthUser, Path(id): Path<Uuid>) -> AppResult<StatusCode> {
    let (row, place) = message_for_user(&state, id, auth.user.id).await?;
    // TODO(10. gün): "mesajları yönet" izni.
    let moderator = matches!(&place, Place::Channel(_, server) if server.owner_id == auth.user.id);
    if row.author_id != auth.user.id && !moderator {
        return Err(AppError::forbidden("Bu mesajı silemezsin."));
    }
    let mut tx = state.db.begin().await?;
    sqlx::query("UPDATE messages SET deleted_at = now(), content = '', mentions = '{}', mentions_everyone = false WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM reactions WHERE message_id = $1").bind(id).execute(&mut *tx).await?;
    let files: Vec<Uuid> = sqlx::query_scalar("DELETE FROM attachments WHERE message_id = $1 RETURNING id")
        .bind(id)
        .fetch_all(&mut *tx)
        .await?;
    tx.commit().await?;
    for file in files {
        uploads::remove_file(&state.config, file).await;
    }

    let channel_id = place.id();
    place.broadcast(&state, &ServerEvent::MessageDeleted { channel_id, message_id: id }).await;
    // Sohbet listesinde bir önceki mesaj görünsün.
    if let Place::Conversation(id, members) = &place {
        send_conversation(&state, *id, members).await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

/// `PUT /api/messages/{id}/reactions/{emoji}`
pub async fn add_reaction(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, emoji)): Path<(Uuid, String)>,
) -> AppResult<Json<Vec<Reaction>>> {
    if !is_reaction_emoji(&emoji) {
        return Err(AppError::bad_request("invalid_emoji", "Tepki olarak sadece emoji kullanılabilir."));
    }
    let (_, place) = message_for_user(&state, id, auth.user.id).await?;
    check_not_blocked(&state, &place).await?;
    let current = messages::reactions(&state.db, &[id]).await?.remove(&id).unwrap_or_default();
    if current.len() >= REACTIONS_PER_MESSAGE && !current.iter().any(|r| r.emoji == emoji) {
        return Err(AppError::bad_request("too_many_reactions", "Bu mesaja daha fazla farklı tepki eklenemez."));
    }
    sqlx::query("INSERT INTO reactions (message_id, emoji, user_id) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING")
        .bind(id)
        .bind(&emoji)
        .bind(auth.user.id)
        .execute(&state.db)
        .await?;
    broadcast_reactions(&state, &place, id).await
}

/// `DELETE /api/messages/{id}/reactions/{emoji}`: kendi tepkisini geri alır.
pub async fn remove_reaction(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, emoji)): Path<(Uuid, String)>,
) -> AppResult<Json<Vec<Reaction>>> {
    let (_, place) = message_for_user(&state, id, auth.user.id).await?;
    sqlx::query("DELETE FROM reactions WHERE message_id = $1 AND emoji = $2 AND user_id = $3")
        .bind(id)
        .bind(&emoji)
        .bind(auth.user.id)
        .execute(&state.db)
        .await?;
    broadcast_reactions(&state, &place, id).await
}

async fn broadcast_reactions(state: &AppState, place: &Place, id: Uuid) -> AppResult<Json<Vec<Reaction>>> {
    let reactions = messages::reactions(&state.db, &[id]).await?.remove(&id).unwrap_or_default();
    let event = ServerEvent::ReactionsUpdated { channel_id: place.id(), message_id: id, reactions: reactions.clone() };
    place.broadcast(state, &event).await;
    Ok(Json(reactions))
}

/// `GET /api/unread`
pub async fn unread(State(state): State<AppState>, auth: AuthUser) -> AppResult<Json<Vec<Unread>>> {
    Ok(Json(messages::unread(&state.db, auth.user.id).await?))
}

/// `PUT /api/channels/{id}/read`
pub async fn mark_read(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(channel_id): Path<Uuid>,
    Json(req): Json<MarkRead>,
) -> AppResult<StatusCode> {
    place_for_user(&state, channel_id, auth.user.id).await?;
    // Var olmayan (ör. gelecekteki) bir id ile sonraki mesajlar okunmuş sayılmasın.
    let exists: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM messages WHERE id = $1 AND COALESCE(channel_id, conversation_id) = $2)")
            .bind(req.message_id)
            .bind(channel_id)
            .fetch_one(&state.db)
            .await?;
    if !exists {
        return Err(AppError::not_found("Mesaj bulunamadı."));
    }
    messages::mark_read(&state.db, auth.user.id, channel_id, req.message_id).await?;
    state.hub.send_to_user(auth.user.id, &ServerEvent::ReadUpdated { channel_id, message_id: req.message_id });
    Ok(StatusCode::NO_CONTENT)
}
