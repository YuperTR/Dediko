//! Arkadaşlık istekleri, engelleme, kullanıcı arama ve DM sohbetleri.

use shared::ts;
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use shared::{
    Conversation, OpenConversation, Presence, PublicUser, Relationship, ServerEvent, USER_SEARCH_LIMIT,
    USER_SEARCH_MIN, UserSearchQuery,
};
use uuid::Uuid;

use crate::{
    AppState,
    auth::AuthUser,
    db::{social, users::UserRow},
    error::{AppError, AppResult},
};

/// İşlem yapılacak diğer kullanıcı; kendisi olamaz.
async fn other_user(state: &AppState, me: Uuid, id: Uuid) -> AppResult<UserRow> {
    if id == me {
        return Err(AppError::bad_request("self", ts!("Bu işlemi kendinle yapamazsın.", "You can't do that with yourself.")));
    }
    UserRow::find(&state.db, id)
        .await?
        .ok_or_else(|| AppError::not_found(ts!("Kullanıcı bulunamadı.", "User not found.")))
}

async fn i_blocked(state: &AppState, me: Uuid, other: Uuid) -> AppResult<bool> {
    Ok(
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM blocks WHERE blocker_id = $1 AND blocked_id = $2)")
            .bind(me)
            .bind(other)
            .fetch_one(&state.db)
            .await?,
    )
}

/// `viewer`'ın `other` ile güncel ilişkisini viewer'ın sekmelerine bildirir.
async fn notify_relation(state: &AppState, viewer: Uuid, other: Uuid) -> AppResult<Option<Relationship>> {
    let rel = social::relationships(&state.db, &state.hub, viewer, Some(other)).await?.pop();
    let event = match &rel {
        Some(rel) => ServerEvent::RelationUpdated(rel.clone()),
        None => ServerEvent::RelationRemoved { user_id: other },
    };
    state.hub.send_to_user(viewer, &event);
    Ok(rel)
}

/// `GET /api/relationships`
pub async fn relationships(State(state): State<AppState>, auth: AuthUser) -> AppResult<Json<Vec<Relationship>>> {
    Ok(Json(social::relationships(&state.db, &state.hub, auth.user.id, None).await?))
}

/// `PUT /api/friends/{id}`: istek gönderir; karşıdan bekleyen istek varsa kabul eder.
pub async fn add_friend(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Relationship>> {
    let me = auth.user.id;
    other_user(&state, me, id).await?;
    if i_blocked(&state, me, id).await? {
        return Err(AppError::conflict("blocked", ts!("Bu kişiyi engelledin. Önce engeli kaldır.", "You blocked this person. Unblock them first.")));
    }
    if social::blocked_between(&state.db, me, id).await? {
        return Err(AppError::forbidden(ts!("Bu kişiye arkadaşlık isteği gönderemezsin.", "You can't send this person a friend request.")));
    }
    // Tek sorgu: iki kişi aynı anda istek gönderirse ikincisi kabul sayılır.
    sqlx::query(
        "INSERT INTO friendships (user_a, user_b, requested_by) VALUES (LEAST($1, $2), GREATEST($1, $2), $1)
         ON CONFLICT (user_a, user_b) DO UPDATE SET state = 'accepted'
         WHERE friendships.requested_by <> EXCLUDED.requested_by",
    )
    .bind(me)
    .bind(id)
    .execute(&state.db)
    .await?;
    notify_relation(&state, id, me).await?;
    let rel = notify_relation(&state, me, id).await?;
    rel.map(Json).ok_or_else(|| AppError::not_found(ts!("İstek bulunamadı.", "Request not found.")))
}

/// `DELETE /api/friends/{id}`: arkadaşlıktan çıkarır, isteği reddeder ya da geri çeker.
pub async fn remove_friend(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> AppResult<StatusCode> {
    let me = auth.user.id;
    let deleted = sqlx::query("DELETE FROM friendships WHERE user_a = LEAST($1, $2) AND user_b = GREATEST($1, $2)")
        .bind(me)
        .bind(id)
        .execute(&state.db)
        .await?;
    if deleted.rows_affected() > 0 {
        notify_relation(&state, me, id).await?;
        notify_relation(&state, id, me).await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Engel değişince DM'deki çevrimiçi bilgisi de değişir; iki tarafa da bildir.
async fn refresh_dm(state: &AppState, a: Uuid, b: Uuid) -> AppResult<()> {
    let Some(id) = social::find_dm(&state.db, a, b).await? else { return Ok(()) };
    for viewer in [a, b] {
        // Boş sohbet, onu açmamış olanın listesine eklenmesin.
        let visible = social::conversations(&state.db, &state.hub, viewer, None).await?;
        if let Some(c) = visible.into_iter().find(|c| c.id == id) {
            state.hub.send_to_user(viewer, &ServerEvent::ConversationUpdated(c));
        }
    }
    Ok(())
}

/// `PUT /api/blocks/{id}`: engeller; varsa arkadaşlık ve istekler silinir.
pub async fn block(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Relationship>> {
    let me = auth.user.id;
    other_user(&state, me, id).await?;
    let mut tx = state.db.begin().await?;
    let removed = sqlx::query("DELETE FROM friendships WHERE user_a = LEAST($1, $2) AND user_b = GREATEST($1, $2)")
        .bind(me)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO blocks (blocker_id, blocked_id) VALUES ($1, $2) ON CONFLICT DO NOTHING")
        .bind(me)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    // Karşı tarafa engellendiği söylenmez; sadece arkadaşlık listesinden düşer.
    if removed.rows_affected() > 0 {
        notify_relation(&state, id, me).await?;
    }
    refresh_dm(&state, me, id).await?;
    let rel = notify_relation(&state, me, id).await?;
    rel.map(Json).ok_or_else(|| AppError::not_found(ts!("Kullanıcı bulunamadı.", "User not found.")))
}

/// `DELETE /api/blocks/{id}`
pub async fn unblock(State(state): State<AppState>, auth: AuthUser, Path(id): Path<Uuid>) -> AppResult<StatusCode> {
    let me = auth.user.id;
    let deleted = sqlx::query("DELETE FROM blocks WHERE blocker_id = $1 AND blocked_id = $2")
        .bind(me)
        .bind(id)
        .execute(&state.db)
        .await?;
    if deleted.rows_affected() > 0 {
        notify_relation(&state, me, id).await?;
        refresh_dm(&state, me, id).await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

/// `GET /api/users/search?q=...`: kullanıcı adı ya da görünen ad. Beni engelleyenler çıkmaz.
pub async fn search_users(
    State(state): State<AppState>,
    auth: AuthUser,
    Query(query): Query<UserSearchQuery>,
) -> AppResult<Json<Vec<PublicUser>>> {
    let q = query.q.trim().trim_start_matches('@');
    if q.chars().count() < USER_SEARCH_MIN {
        return Ok(Json(Vec::new()));
    }
    // LIKE'ın özel karakterleri (kullanıcı adında "_" olabilir) düz metin sayılsın.
    let pattern = q.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
    let rows: Vec<UserRow> = sqlx::query_as(
        "SELECT * FROM users u
         WHERE u.deleted_at IS NULL AND u.id <> $1
           AND (u.username ILIKE '%' || $2 || '%' OR u.display_name ILIKE '%' || $2 || '%')
           AND NOT EXISTS (SELECT 1 FROM blocks b WHERE b.blocker_id = u.id AND b.blocked_id = $1)
         ORDER BY lower(u.username) <> lower($3), NOT (u.username ILIKE $2 || '%'), lower(u.username)
         LIMIT $4",
    )
    .bind(auth.user.id)
    .bind(pattern)
    .bind(q)
    .bind(USER_SEARCH_LIMIT)
    .fetch_all(&state.db)
    .await?;
    let users = rows
        .iter()
        .map(|u| {
            // Tanımadığın biri aramayla çevrimiçi olup olmadığını göremesin.
            let mut user = u.to_public(&state.hub);
            user.presence = Presence::Offline;
            user.custom_status = None;
            user
        })
        .collect();
    Ok(Json(users))
}

/// `GET /api/conversations`
pub async fn conversations(State(state): State<AppState>, auth: AuthUser) -> AppResult<Json<Vec<Conversation>>> {
    Ok(Json(social::conversations(&state.db, &state.hub, auth.user.id, None).await?))
}

/// `POST /api/conversations`: kişiyle olan DM'i açar, yoksa oluşturur.
pub async fn open_conversation(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(req): Json<OpenConversation>,
) -> AppResult<Json<Conversation>> {
    let me = auth.user.id;
    other_user(&state, me, req.user_id).await?;
    let id = match social::find_dm(&state.db, me, req.user_id).await? {
        Some(id) => id,
        None => {
            if social::blocked_between(&state.db, me, req.user_id).await? {
                return Err(AppError::forbidden(ts!("Bu kişiye mesaj gönderemezsin.", "You can't message this person.")));
            }
            let mut tx = state.db.begin().await?;
            // İki taraf aynı anda açarsa ikincisi var olanı alır (DO UPDATE, id dönsün diye).
            let id: Uuid = sqlx::query_scalar(
                "INSERT INTO conversations (kind, created_by, dm_a, dm_b)
                 VALUES ('dm', $1, LEAST($1, $2), GREATEST($1, $2))
                 ON CONFLICT (dm_a, dm_b) DO UPDATE SET kind = 'dm' RETURNING id",
            )
            .bind(me)
            .bind(req.user_id)
            .fetch_one(&mut *tx)
            .await?;
            sqlx::query(
                "INSERT INTO conversation_members (conversation_id, user_id) VALUES ($1, $2), ($1, $3)
                 ON CONFLICT DO NOTHING",
            )
            .bind(id)
            .bind(me)
            .bind(req.user_id)
            .execute(&mut *tx)
            .await?;
            tx.commit().await?;
            id
        }
    };
    let conversation = social::conversations(&state.db, &state.hub, me, Some(id))
        .await?
        .pop()
        .ok_or_else(|| AppError::not_found(ts!("Sohbet bulunamadı.", "Conversation not found.")))?;
    // Diğer sekmelerim de görsün. Karşı taraf ilk mesajla birlikte görecek.
    state.hub.send_to_user(me, &ServerEvent::ConversationUpdated(conversation.clone()));
    Ok(Json(conversation))
}
