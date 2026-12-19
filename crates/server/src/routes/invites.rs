//! Davet bağlantıları.

use shared::ts;
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use chrono::{Duration, Utc};
use shared::{CreateInvite, Invite, InvitePreview, Perm, ServerDetail, ServerEvent};
use uuid::Uuid;

use crate::{
    AppState,
    auth::AuthUser,
    db::{
        access::Access,
        servers::{self, InviteRow, ServerRow},
    },
    error::{AppError, AppResult},
};

const CODE_LEN: usize = 8;
const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789";

/// Karıştırılabilen karakterler (0/O, 1/l/I) olmadan 8 karakterlik rastgele kod.
fn new_code() -> AppResult<String> {
    let mut code = String::with_capacity(CODE_LEN);
    let mut buf = [0u8; 32];
    while code.len() < CODE_LEN {
        getrandom::fill(&mut buf).map_err(AppError::internal)?;
        // Eşit dağılım için alfabe boyunun katlarının üstündeki baytlar atlanır.
        let limit = 256 - (256 % ALPHABET.len());
        for &b in buf.iter().filter(|&&b| (b as usize) < limit) {
            if code.len() == CODE_LEN {
                break;
            }
            code.push(ALPHABET[b as usize % ALPHABET.len()] as char);
        }
    }
    Ok(code)
}

/// `POST /api/servers/{id}/invites`
pub async fn create(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(server_id): Path<Uuid>,
    Json(req): Json<CreateInvite>,
) -> AppResult<(StatusCode, Json<Invite>)> {
    Access::require(&state.db, server_id, auth.user.id, Perm::CreateInvite).await?;
    if req.max_uses.is_some_and(|n| !(1..=1000).contains(&n)) {
        return Err(AppError::bad_request("invalid_max_uses", ts!("Kullanım sınırı 1-1000 arasında olmalı.", "Usage limit must be between 1 and 1000.")));
    }
    if req.expires_in_hours.is_some_and(|h| !(1..=24 * 30).contains(&h)) {
        return Err(AppError::bad_request("invalid_expiry", ts!("Süre 1 saat ile 30 gün arasında olmalı.", "Duration must be between 1 hour and 30 days.")));
    }
    let expires_at = req.expires_in_hours.map(|h| Utc::now() + Duration::hours(h));

    let row: InviteRow = sqlx::query_as(
        "INSERT INTO invites (code, server_id, created_by, max_uses, expires_at)
         VALUES ($1, $2, $3, $4, $5) RETURNING *",
    )
    .bind(new_code()?)
    .bind(server_id)
    .bind(auth.user.id)
    .bind(req.max_uses)
    .bind(expires_at)
    .fetch_one(&state.db)
    .await?;
    Ok((StatusCode::CREATED, Json(row.into_api())))
}

/// `GET /api/servers/{id}/invites`: sunucunun geçerli davetleri ("sunucuyu yönet" izni gerekir).
pub async fn list(State(state): State<AppState>, auth: AuthUser, Path(server_id): Path<Uuid>) -> AppResult<Json<Vec<Invite>>> {
    Access::require(&state.db, server_id, auth.user.id, Perm::ManageServer).await?;
    let rows: Vec<InviteRow> = sqlx::query_as(
        "SELECT * FROM invites WHERE server_id = $1
           AND (expires_at IS NULL OR expires_at > now())
           AND (max_uses IS NULL OR uses < max_uses)
         ORDER BY created_at DESC",
    )
    .bind(server_id)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(rows.into_iter().map(InviteRow::into_api).collect()))
}

async fn find(state: &AppState, code: &str) -> AppResult<InviteRow> {
    sqlx::query_as("SELECT * FROM invites WHERE code = $1")
        .bind(code)
        .fetch_optional(&state.db)
        .await?
        .ok_or_else(|| AppError::not_found(ts!("Davet bulunamadı ya da silinmiş.", "Invite not found or deleted.")))
}

/// `DELETE /api/invites/{code}`: daveti oluşturan ya da sunucuyu yönetebilenler silebilir.
pub async fn delete(State(state): State<AppState>, auth: AuthUser, Path(code): Path<String>) -> AppResult<StatusCode> {
    let invite = find(&state, &code).await?;
    let access = Access::load(&state.db, invite.server_id, auth.user.id).await?;
    if invite.created_by != auth.user.id && !access.can(Perm::ManageServer) {
        return Err(AppError::forbidden(ts!("Bu daveti silemezsin.", "You can't delete this invite.")));
    }
    sqlx::query("DELETE FROM invites WHERE code = $1").bind(&code).execute(&state.db).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `GET /api/invites/{code}`: davet önizlemesi.
pub async fn preview(State(state): State<AppState>, auth: AuthUser, Path(code): Path<String>) -> AppResult<Json<InvitePreview>> {
    let invite = find(&state, &code).await?;
    invite.check_usable().map_err(|m| AppError::new(StatusCode::GONE, "invite_unusable", m))?;
    let server: ServerRow = sqlx::query_as("SELECT * FROM servers WHERE id = $1")
        .bind(invite.server_id)
        .fetch_one(&state.db)
        .await?;
    let (member_count, already_member): (i64, bool) = sqlx::query_as(
        "SELECT count(*), bool_or(user_id = $2) IS TRUE FROM server_members WHERE server_id = $1",
    )
    .bind(server.id)
    .bind(auth.user.id)
    .fetch_one(&state.db)
    .await?;
    Ok(Json(InvitePreview {
        code: invite.code,
        server: server.summary(),
        member_count,
        expires_at: invite.expires_at,
        already_member,
    }))
}

/// `POST /api/invites/{code}/accept`: sunucuya katılır. Zaten üyeyse daveti harcamaz.
pub async fn accept(State(state): State<AppState>, auth: AuthUser, Path(code): Path<String>) -> AppResult<Json<ServerDetail>> {
    let mut tx = state.db.begin().await?;
    // FOR UPDATE: aynı anda iki kişi son kullanım hakkını alamasın.
    let invite: InviteRow = sqlx::query_as("SELECT * FROM invites WHERE code = $1 FOR UPDATE")
        .bind(&code)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::not_found(ts!("Davet bulunamadı ya da silinmiş.", "Invite not found or deleted.")))?;

    let banned: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM bans WHERE server_id = $1 AND user_id = $2)")
        .bind(invite.server_id)
        .bind(auth.user.id)
        .fetch_one(&mut *tx)
        .await?;
    if banned {
        return Err(AppError::forbidden(ts!("Bu sunucudan yasaklandın; katılamazsın.", "You are banned from this server and can't join.")));
    }

    let joined = sqlx::query(
        "INSERT INTO server_members (server_id, user_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
    )
    .bind(invite.server_id)
    .bind(auth.user.id)
    .execute(&mut *tx)
    .await?
    .rows_affected()
        == 1;

    if joined {
        invite.check_usable().map_err(|m| AppError::new(StatusCode::GONE, "invite_unusable", m))?;
        sqlx::query("UPDATE invites SET uses = uses + 1 WHERE code = $1")
            .bind(&code)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;

    let server = ServerRow::for_member(&state.db, invite.server_id, auth.user.id).await?;
    if joined {
        tracing::info!(server = %server.name, user = %auth.user.username, "sunucuya katıldı");
        state.hub.send_to_user(auth.user.id, &ServerEvent::ServerAdded(server.summary()));
        let member = servers::member(&state.db, &state.hub, &server, auth.user.id).await?;
        state
            .hub
            .send_to_server(&state.db, server.id, &ServerEvent::MemberJoined { server_id: server.id, member })
            .await;
    }
    Ok(Json(super::servers::detail(&state, server.id, auth.user.id).await?))
}
