//! Moderasyon: atma, yasaklama, susturma ve zaman aşımı.

use shared::ts;
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use chrono::{DateTime, Duration, Utc};
use shared::{AuditAction, BAN_REASON_MAX, Ban, BanMember, Member, MessageAuthor, MuteMember, Perm, ServerEvent, TIMEOUT_MAX_MINUTES};
use uuid::Uuid;

use super::roles::broadcast_member;
use crate::{
    AppState,
    auth::AuthUser,
    db::access::{self, Access},
    error::{AppError, AppResult, check_len},
};

/// İşlemi yapanın izni var mı ve hedeften üstte mi? `true`: hedef şu an üye.
pub(super) async fn check_target(state: &AppState, server_id: Uuid, actor: Uuid, target: Uuid, perm: Perm) -> AppResult<(Access, bool)> {
    let access = Access::require(&state.db, server_id, actor, perm).await?;
    if actor == target {
        return Err(AppError::bad_request("self", ts!("Bunu kendine yapamazsın.", "You can't do that to yourself.")));
    }
    let standing = access::standings(&state.db, &access.server).await?.remove(&target);
    if let Some(s) = &standing {
        if !access.standing.outranks(s, &access.roles) {
            return Err(AppError::forbidden(ts!("Bu kişinin rolü seninkiyle aynı sırada ya da daha üstte.", "This person's role is at or above yours.")));
        }
    }
    Ok((access, standing.is_some()))
}

fn not_member() -> AppError {
    AppError::not_found(ts!("Üye bulunamadı.", "Member not found."))
}

/// Üyeliği siler ve herkese bildirir.
async fn remove_member(state: &AppState, server_id: Uuid, user_id: Uuid) -> AppResult<()> {
    sqlx::query("DELETE FROM server_members WHERE server_id = $1 AND user_id = $2")
        .bind(server_id)
        .bind(user_id)
        .execute(&state.db)
        .await?;
    state.hub.send_to_user(user_id, &ServerEvent::ServerRemoved { server_id });
    state.hub.send_to_server(&state.db, server_id, &ServerEvent::MemberLeft { server_id, user_id }).await;
    super::voice::left_server(state, server_id, user_id).await;
    Ok(())
}

/// `DELETE /api/servers/{id}/members/{user}`: atar; yeni bir davetle geri dönebilir.
pub async fn kick(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((server_id, user_id)): Path<(Uuid, Uuid)>,
) -> AppResult<StatusCode> {
    let (_, is_member) = check_target(&state, server_id, auth.user.id, user_id, Perm::KickMembers).await?;
    if !is_member {
        return Err(not_member());
    }
    remove_member(&state, server_id, user_id).await?;
    super::audit::log(&state, server_id, Some(auth.user.id), AuditAction::MemberKicked, None, Some(user_id), None).await;
    Ok(StatusCode::NO_CONTENT)
}

/// `PUT /api/servers/{id}/members/{user}/mute`: süre verilirse zaman aşımı, verilmezse süresiz susturma.
pub async fn mute(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((server_id, user_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<MuteMember>,
) -> AppResult<Json<Member>> {
    if req.minutes.is_some_and(|m| !(1..=TIMEOUT_MAX_MINUTES).contains(&m)) {
        return Err(AppError::bad_request("invalid_duration", ts!("Süre 1 dakika ile 28 gün arasında olmalı.", "Duration must be between 1 minute and 28 days.")));
    }
    let (access, is_member) = check_target(&state, server_id, auth.user.id, user_id, Perm::MuteMembers).await?;
    if !is_member {
        return Err(not_member());
    }
    let target = Access::load(&state.db, server_id, user_id).await?;
    if target.can(Perm::Administrator) {
        return Err(AppError::bad_request("administrator", ts!("Yöneticiler susturulamaz.", "Administrators can't be muted.")));
    }
    let until: Option<DateTime<Utc>> = req.minutes.map(|m| Utc::now() + Duration::minutes(m));
    sqlx::query(
        "INSERT INTO server_mutes (server_id, user_id, until) VALUES ($1, $2, $3)
         ON CONFLICT (server_id, user_id) DO UPDATE SET until = EXCLUDED.until",
    )
    .bind(server_id)
    .bind(user_id)
    .bind(until)
    .execute(&state.db)
    .await?;
    let minutes = req.minutes.map(|m| m.to_string());
    super::audit::log(&state, server_id, Some(auth.user.id), AuditAction::MemberMuted, None, Some(user_id), minutes.as_deref()).await;
    Ok(Json(broadcast_member(&state, &access.server, user_id).await?))
}

/// `DELETE /api/servers/{id}/members/{user}/mute`
pub async fn unmute(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((server_id, user_id)): Path<(Uuid, Uuid)>,
) -> AppResult<Json<Member>> {
    let (access, is_member) = check_target(&state, server_id, auth.user.id, user_id, Perm::MuteMembers).await?;
    if !is_member {
        return Err(not_member());
    }
    let removed = sqlx::query("DELETE FROM server_mutes WHERE server_id = $1 AND user_id = $2")
        .bind(server_id)
        .bind(user_id)
        .execute(&state.db)
        .await?;
    if removed.rows_affected() > 0 {
        super::audit::log(&state, server_id, Some(auth.user.id), AuditAction::MemberUnmuted, None, Some(user_id), None).await;
    }
    Ok(Json(broadcast_member(&state, &access.server, user_id).await?))
}

/// `GET /api/servers/{id}/bans`
pub async fn bans(State(state): State<AppState>, auth: AuthUser, Path(server_id): Path<Uuid>) -> AppResult<Json<Vec<Ban>>> {
    Access::require(&state.db, server_id, auth.user.id, Perm::BanMembers).await?;
    let rows: Vec<(Uuid, String, Option<String>, Option<String>, String, Option<String>, DateTime<Utc>)> = sqlx::query_as(
        "SELECT u.id, u.username, u.display_name, u.avatar_url, b.reason, COALESCE(a.display_name, a.username), b.created_at
         FROM bans b JOIN users u ON u.id = b.user_id LEFT JOIN users a ON a.id = b.banned_by
         WHERE b.server_id = $1 ORDER BY b.created_at DESC",
    )
    .bind(server_id)
    .fetch_all(&state.db)
    .await?;
    let list = rows.into_iter().map(|(id, username, display_name, avatar_url, reason, banned_by, created_at)| Ban {
        user: MessageAuthor { id, username, display_name, avatar_url },
        reason,
        banned_by,
        created_at,
    });
    Ok(Json(list.collect()))
}

/// `PUT /api/servers/{id}/bans/{user}`: atar ve geri dönmesini engeller. Üye olmayan da yasaklanabilir.
pub async fn ban(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((server_id, user_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<BanMember>,
) -> AppResult<StatusCode> {
    let (_, is_member) = check_target(&state, server_id, auth.user.id, user_id, Perm::BanMembers).await?;
    let reason = req.reason.trim();
    check_len(reason, BAN_REASON_MAX, ts!("Sebep", "Reason"))?;
    let added = sqlx::query(
        "INSERT INTO bans (server_id, user_id, reason, banned_by)
         SELECT $1, id, $3, $4 FROM users WHERE id = $2 AND deleted_at IS NULL
         ON CONFLICT (server_id, user_id) DO UPDATE SET reason = EXCLUDED.reason",
    )
    .bind(server_id)
    .bind(user_id)
    .bind(reason)
    .bind(auth.user.id)
    .execute(&state.db)
    .await?;
    if added.rows_affected() == 0 {
        return Err(AppError::not_found(ts!("Kullanıcı bulunamadı.", "User not found.")));
    }
    if is_member {
        remove_member(&state, server_id, user_id).await?;
    }
    super::audit::log(&state, server_id, Some(auth.user.id), AuditAction::MemberBanned, None, Some(user_id), Some(reason).filter(|r| !r.is_empty())).await;
    Ok(StatusCode::NO_CONTENT)
}

/// `DELETE /api/servers/{id}/bans/{user}`
pub async fn unban(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((server_id, user_id)): Path<(Uuid, Uuid)>,
) -> AppResult<StatusCode> {
    Access::require(&state.db, server_id, auth.user.id, Perm::BanMembers).await?;
    let removed = sqlx::query("DELETE FROM bans WHERE server_id = $1 AND user_id = $2")
        .bind(server_id)
        .bind(user_id)
        .execute(&state.db)
        .await?;
    if removed.rows_affected() > 0 {
        super::audit::log(&state, server_id, Some(auth.user.id), AuditAction::MemberUnbanned, None, Some(user_id), None).await;
    }
    Ok(StatusCode::NO_CONTENT)
}
