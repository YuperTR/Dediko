//! Mesajla yapılan diğer işler: sabitleme, kaydetme, anket oyu, iletme ve arama.

use shared::t;
use shared::ts;
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use shared::{AuditAction, ChannelKind, FORWARD_MAX, ForwardMessage, Message, PINS_MAX, Perm, Poll, SEARCH_PAGE, SearchQuery, ServerEvent, Vote, search_key};
use uuid::Uuid;

use super::messages::{
    NewMessage, Place, check_can_write, check_not_blocked, check_not_silenced, check_perm, create_message, load_one, message_for_user,
    place_for_user,
};
use crate::{
    AppState,
    auth::AuthUser,
    db::{
        access::{self, Access},
        messages::{self, MessageRow},
        servers, social,
    },
    error::{AppError, AppResult},
    select_messages, uploads,
};

// ---- Sabitleme ----

async fn set_pin(state: &AppState, me: Uuid, id: Uuid, on: bool) -> AppResult<Json<Message>> {
    let (row, place) = message_for_user(state, id, me).await?;
    check_perm(&place, Perm::ManageMessages, ts!("Mesaj sabitleme iznin yok.", "You don't have permission to pin messages."))?;
    if row.pinned != on {
        if on {
            let count: i64 =
                sqlx::query_scalar("SELECT count(*) FROM messages WHERE COALESCE(channel_id, conversation_id) = $1 AND pinned_at IS NOT NULL")
                    .bind(place.id())
                    .fetch_one(&state.db)
                    .await?;
            if count >= PINS_MAX {
                return Err(AppError::bad_request("too_many_pins", t!("En fazla {PINS_MAX} mesaj sabitlenebilir.", "At most {PINS_MAX} messages can be pinned.")));
            }
        }
        sqlx::query("UPDATE messages SET pinned_at = CASE WHEN $2 THEN now() END WHERE id = $1")
            .bind(id)
            .bind(on)
            .execute(&state.db)
            .await?;
        if let Place::Channel(channel, _) = &place {
            let action = if on { AuditAction::MessagePinned } else { AuditAction::MessageUnpinned };
            super::audit::log(state, channel.server_id, Some(me), action, Some(&format!("#{}", channel.name)), Some(row.author_id), None).await;
        }
    }
    let message = load_one(state, id).await?;
    place.broadcast(state, &ServerEvent::MessageUpdated(message.clone())).await;
    Ok(Json(message))
}

/// `PUT /api/messages/{id}/pin`: kanalda "mesajları yönet" izni gerekir; DM'de herkes.
pub async fn pin(State(state): State<AppState>, auth: AuthUser, Path(id): Path<Uuid>) -> AppResult<Json<Message>> {
    set_pin(&state, auth.user.id, id, true).await
}

pub async fn unpin(State(state): State<AppState>, auth: AuthUser, Path(id): Path<Uuid>) -> AppResult<Json<Message>> {
    set_pin(&state, auth.user.id, id, false).await
}

/// `GET /api/channels/{id}/pins`: en son sabitlenen önce.
pub async fn pins(State(state): State<AppState>, auth: AuthUser, Path(id): Path<Uuid>) -> AppResult<Json<Vec<Message>>> {
    place_for_user(&state, id, auth.user.id).await?;
    let rows: Vec<MessageRow> = sqlx::query_as(select_messages!(
        "WHERE COALESCE(m.channel_id, m.conversation_id) = $1 AND m.pinned_at IS NOT NULL AND m.deleted_at IS NULL
         ORDER BY m.pinned_at DESC"
    ))
    .bind(id)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(messages::load(&state.db, rows).await?))
}

// ---- Kayıtlı mesajlar ----

/// Kullanıcının mesajlarını görebildiği bütün kanal ve sohbetler.
async fn my_places(state: &AppState, me: Uuid) -> AppResult<Vec<Uuid>> {
    let mut places = access::visible_channels(&state.db, me).await?;
    places.extend(social::conversation_ids(&state.db, me).await?);
    Ok(places)
}

/// `GET /api/bookmarks`: en son kaydedilen önce. Artık göremediği yerlerdekiler gelmez.
pub async fn bookmarks(State(state): State<AppState>, auth: AuthUser) -> AppResult<Json<Vec<Message>>> {
    let rows: Vec<MessageRow> = sqlx::query_as(select_messages!(
        "JOIN bookmarks b ON b.message_id = m.id AND b.user_id = $1
         WHERE COALESCE(m.channel_id, m.conversation_id) = ANY($2) AND m.deleted_at IS NULL
         ORDER BY b.created_at DESC LIMIT 200"
    ))
    .bind(auth.user.id)
    .bind(my_places(&state, auth.user.id).await?)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(messages::load(&state.db, rows).await?))
}

/// `GET /api/threads`: takip ettiğim ve okunmamış anmam olan dizilerin ilk mesajları; son yanıtlanan önce.
pub async fn threads(State(state): State<AppState>, auth: AuthUser) -> AppResult<Json<Vec<Message>>> {
    let me = auth.user.id;
    let visible = access::visible_channels(&state.db, me).await?;
    let unread: Vec<Uuid> = messages::unread(&state.db, me, &visible).await?.into_iter().filter_map(|u| u.thread).collect();
    let rows: Vec<MessageRow> = sqlx::query_as(select_messages!(
        "JOIN (SELECT t.thread_root, max(t.id::text) AS last FROM messages t
               WHERE t.thread_root IS NOT NULL AND t.deleted_at IS NULL GROUP BY t.thread_root) t ON t.thread_root = m.id
         WHERE COALESCE(m.channel_id, m.conversation_id) = ANY($2) AND (m.id = ANY($3) OR thread_followed(m.id, $1))
         ORDER BY t.last DESC LIMIT 100"
    ))
    .bind(me)
    .bind(my_places(&state, me).await?)
    .bind(unread)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(messages::load(&state.db, rows).await?))
}

/// `PUT /api/bookmarks/{id}`
pub async fn save(State(state): State<AppState>, auth: AuthUser, Path(id): Path<Uuid>) -> AppResult<StatusCode> {
    message_for_user(&state, id, auth.user.id).await?;
    sqlx::query("INSERT INTO bookmarks (user_id, message_id) VALUES ($1, $2) ON CONFLICT DO NOTHING")
        .bind(auth.user.id)
        .bind(id)
        .execute(&state.db)
        .await?;
    state.hub.send_to_user(auth.user.id, &ServerEvent::BookmarkUpdated { message_id: id, saved: true });
    Ok(StatusCode::NO_CONTENT)
}

/// `DELETE /api/bookmarks/{id}`
pub async fn unsave(State(state): State<AppState>, auth: AuthUser, Path(id): Path<Uuid>) -> AppResult<StatusCode> {
    sqlx::query("DELETE FROM bookmarks WHERE user_id = $1 AND message_id = $2")
        .bind(auth.user.id)
        .bind(id)
        .execute(&state.db)
        .await?;
    state.hub.send_to_user(auth.user.id, &ServerEvent::BookmarkUpdated { message_id: id, saved: false });
    Ok(StatusCode::NO_CONTENT)
}

// ---- Anket ----

/// `PUT /api/messages/{id}/vote`
pub async fn vote(State(state): State<AppState>, auth: AuthUser, Path(id): Path<Uuid>, Json(req): Json<Vote>) -> AppResult<Json<Poll>> {
    let (_, place) = message_for_user(&state, id, auth.user.id).await?;
    check_not_blocked(&state, &place).await?;
    if let Place::Channel(_, access) = &place {
        check_not_silenced(access)?;
    }
    let load = async || -> AppResult<Poll> {
        messages::polls(&state.db, &[id]).await?.remove(&id).ok_or_else(|| AppError::bad_request("not_a_poll", ts!("Bu mesaj bir anket değil.", "This message is not a poll.")))
    };
    let poll = load().await?;
    if poll.is_closed(chrono::Utc::now()) {
        return Err(AppError::bad_request("poll_closed", ts!("Bu anket kapandı.", "This poll is closed.")));
    }
    let mut options = req.options;
    options.sort();
    options.dedup();
    let valid = options.iter().all(|o| (0..poll.options.len() as i32).contains(o));
    if !valid || (!poll.multiple && options.len() > 1) {
        return Err(AppError::bad_request("invalid_vote", ts!("Geçersiz seçim.", "Invalid choice.")));
    }
    let mut tx = state.db.begin().await?;
    sqlx::query("DELETE FROM poll_votes WHERE message_id = $1 AND user_id = $2 AND NOT position = ANY($3)")
        .bind(id)
        .bind(auth.user.id)
        .bind(&options)
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO poll_votes (message_id, position, user_id) SELECT $1, unnest($3::int[]), $2 ON CONFLICT DO NOTHING")
        .bind(id)
        .bind(auth.user.id)
        .bind(&options)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    let poll = load().await?;
    let event = ServerEvent::PollUpdated { channel_id: place.id(), message_id: id, poll: poll.clone() };
    place.broadcast(&state, &event).await;
    Ok(Json(poll))
}

// ---- İletme ----

/// `POST /api/messages/{id}/forward`: metin ve dosyalar kopyalanır. Anmalar kimseye haber vermez.
pub async fn forward(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<ForwardMessage>,
) -> AppResult<(StatusCode, Json<Vec<Message>>)> {
    let me = auth.user.id;
    message_for_user(&state, id, me).await?;
    let source = load_one(&state, id).await?;
    if source.poll.is_some() {
        return Err(AppError::bad_request("poll", ts!("Anketler iletilemez.", "Polls can't be forwarded.")));
    }
    let mut to = req.to;
    to.sort();
    to.dedup();
    if to.is_empty() || to.len() > FORWARD_MAX {
        return Err(AppError::bad_request("invalid_targets", t!("1-{FORWARD_MAX} yer seçmelisin.", "Pick 1-{FORWARD_MAX} places.")));
    }
    // Önce hepsini denetle ki bir kısmına gidip kalanında hata vermesin.
    let mut places = Vec::new();
    for target in to {
        let place = place_for_user(&state, target, me).await?;
        check_can_write(&state, &place).await?;
        if !source.attachments.is_empty() {
            check_perm(&place, Perm::AttachFiles, ts!("Seçtiğin kanallardan birine dosya gönderme iznin yok.", "You can't send files to one of the channels you picked."))?;
        }
        places.push(place);
    }
    let mut out = Vec::new();
    for place in places {
        let mut attachments = Vec::new();
        for a in &source.attachments {
            let copy = Uuid::new_v4();
            tokio::fs::copy(uploads::file_path(&state.config, a.id), uploads::file_path(&state.config, copy)).await?;
            sqlx::query(
                "INSERT INTO attachments (id, uploader_id, name, content_type, size, width, height, voice_ms, voice_wave)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
            )
            .bind(copy)
            .bind(me)
            .bind(&a.name)
            .bind(&a.content_type)
            .bind(a.size)
            .bind(a.width)
            .bind(a.height)
            .bind(a.voice.as_ref().map(|v| v.ms))
            .bind(a.voice.as_ref().map(|v| &v.wave))
            .execute(&state.db)
            .await?;
            attachments.push(copy);
        }
        let new = NewMessage { content: source.content.clone(), attachments, forwarded: true, sticker: source.sticker.clone(), ..Default::default() };
        out.push(create_message(&state, me, &place, new).await?);
    }
    Ok((StatusCode::CREATED, Json(out)))
}

// ---- Arama ----

/// Yazılanı PostgreSQL sorgusuna çevirir: her kelime, kelime başından eşleşir.
fn to_tsquery(text: &str) -> String {
    search_key(text)
        .split_whitespace()
        .map(|w| w.chars().filter(|c| !matches!(c, '\'' | '\\' | '\0')).collect::<String>())
        .filter(|w| w.chars().any(char::is_alphanumeric))
        .map(|w| format!("'{w}':*"))
        .collect::<Vec<_>>()
        .join(" & ")
}

/// `GET /api/search`: sadece görebildiği yerlerde; en yeniler önce.
pub async fn search(State(state): State<AppState>, auth: AuthUser, Query(q): Query<SearchQuery>) -> AppResult<Json<Vec<Message>>> {
    let me = auth.user.id;
    let text = to_tsquery(&q.q);
    let nothing = text.is_empty() && q.author.is_none() && q.after.is_none() && q.before.is_none() && !q.files;
    // Yazılan şey sadece noktalama ise her şeyi değil, hiçbir şeyi getir.
    if nothing || (text.is_empty() && !q.q.trim().is_empty()) {
        return Ok(Json(vec![]));
    }
    let places = match (q.place, q.server) {
        (Some(place), _) => vec![place_for_user(&state, place, me).await?.id()],
        (None, Some(server)) => {
            let access = Access::load(&state.db, server, me).await?;
            let channels = access.visible(servers::channels(&state.db, server).await?);
            channels.into_iter().filter(|c| c.kind != ChannelKind::Voice).map(|c| c.id).collect()
        }
        (None, None) => my_places(&state, me).await?,
    };
    let rows: Vec<MessageRow> = sqlx::query_as(select_messages!(
        "WHERE (m.channel_id = ANY($1) OR m.conversation_id = ANY($1)) AND m.deleted_at IS NULL
           AND ($2 = '' OR m.search @@ to_tsquery('simple', $2))
           AND ($3::uuid IS NULL OR m.author_id = $3)
           AND ($4::timestamptz IS NULL OR m.created_at >= $4)
           AND ($5::timestamptz IS NULL OR m.created_at < $5)
           AND (NOT $6 OR EXISTS (SELECT 1 FROM attachments a WHERE a.message_id = m.id))
           AND ($7::uuid IS NULL OR m.id < $7)
         ORDER BY m.id DESC LIMIT $8"
    ))
    .bind(places)
    .bind(text)
    .bind(q.author)
    .bind(q.after)
    .bind(q.before)
    .bind(q.files)
    .bind(q.cursor)
    .bind(SEARCH_PAGE)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(messages::load(&state.db, rows).await?))
}

#[cfg(test)]
mod tests {
    use super::to_tsquery;

    #[test]
    fn queries() {
        assert_eq!(to_tsquery("  Toplantı  saat "), "'toplanti':* & 'saat':*");
        assert_eq!(to_tsquery("a' | !b \\"), "'a':* & '!b':*");
        assert_eq!(to_tsquery("!!! ' &"), "");
    }
}
