//! Yönetici paneli. Yöneticiler `ADMIN_USERS` ayarındaki kullanıcı adlarıdır; başkası bu
//! uçları hiç görmez (404). Kimse kendini ya da başka bir yöneticiyi askıya alamaz.

use std::sync::OnceLock;

use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use chrono::NaiveDate;
use shared::{ADMIN_DAYS, ADMIN_PAGE, AdminQuery, AdminServer, AdminStats, AdminUser, DayCount, ServerSummary, TempPassword, ts};
use uuid::Uuid;

use crate::{
    AppState,
    auth::AuthUser,
    db::servers::ServerRow,
    error::{AppError, AppResult},
};

static ADMINS: OnceLock<Vec<String>> = OnceLock::new();

pub fn init(users: Vec<String>) {
    if !users.is_empty() {
        tracing::info!(yöneticiler = %users.join(", "), "yönetici paneli açık");
    }
    let _ = ADMINS.set(users);
}

pub fn is_admin(username: &str) -> bool {
    ADMINS.get().is_some_and(|l| l.iter().any(|u| u.eq_ignore_ascii_case(username)))
}

fn require(auth: &AuthUser) -> AppResult<()> {
    if is_admin(&auth.user.username) { Ok(()) } else { Err(AppError::not_found(ts!("Sayfa bulunamadı.", "Page not found."))) }
}

/// LIKE'ın özel karakterleri aranan metinde düz karakter sayılsın.
fn like(q: &str) -> String {
    q.trim().replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")
}

/// `GET /api/admin/stats`
pub async fn stats(State(state): State<AppState>, auth: AuthUser) -> AppResult<Json<AdminStats>> {
    require(&auth)?;
    let db = &state.db;
    let (users, suspended, new_users_week, servers, public_servers, conversations, messages, messages_today, attachments, attachment_bytes): (i64, i64, i64, i64, i64, i64, i64, i64, i64, i64) =
        sqlx::query_as(
            "SELECT (SELECT count(*) FROM users WHERE deleted_at IS NULL),
                    (SELECT count(*) FROM users WHERE deleted_at IS NULL AND suspended_at IS NOT NULL),
                    (SELECT count(*) FROM users WHERE deleted_at IS NULL AND created_at > now() - interval '7 days'),
                    (SELECT count(*) FROM servers),
                    (SELECT count(*) FROM servers WHERE is_public),
                    (SELECT count(*) FROM conversations),
                    (SELECT count(*) FROM messages WHERE deleted_at IS NULL),
                    (SELECT count(*) FROM messages WHERE deleted_at IS NULL AND created_at >= date_trunc('day', now())),
                    (SELECT count(*) FROM attachments WHERE message_id IS NOT NULL),
                    (SELECT COALESCE(sum(size), 0)::BIGINT FROM attachments WHERE message_id IS NOT NULL)",
        )
        .fetch_one(db)
        .await?;
    let days: Vec<(NaiveDate, i64, i64)> = sqlx::query_as(
        "SELECT d::date,
                (SELECT count(*) FROM messages m WHERE m.deleted_at IS NULL AND m.created_at >= d AND m.created_at < d + interval '1 day'),
                (SELECT count(*) FROM users u WHERE u.deleted_at IS NULL AND u.created_at >= d AND u.created_at < d + interval '1 day')
         FROM generate_series(date_trunc('day', now()) - make_interval(days => $1 - 1), date_trunc('day', now()), interval '1 day') d
         ORDER BY d",
    )
    .bind(ADMIN_DAYS as i32)
    .fetch_all(db)
    .await?;
    let ids: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM users WHERE deleted_at IS NULL").fetch_all(db).await?;
    let online = ids.iter().filter(|id| state.hub.is_online(**id)).count() as i64;
    Ok(Json(AdminStats {
        users,
        online,
        suspended,
        new_users_week,
        servers,
        public_servers,
        conversations,
        messages,
        messages_today,
        attachments,
        attachment_bytes,
        daily: days.into_iter().map(|(day, messages, users)| DayCount { day, messages, users }).collect(),
    }))
}

#[derive(sqlx::FromRow)]
struct UserListRow {
    id: Uuid,
    username: String,
    display_name: Option<String>,
    avatar_url: Option<String>,
    email: String,
    created_at: chrono::DateTime<chrono::Utc>,
    suspended: bool,
    servers: i64,
    messages: i64,
}

/// `GET /api/admin/users?q=`: en yeni hesap önce.
pub async fn users(State(state): State<AppState>, auth: AuthUser, Query(q): Query<AdminQuery>) -> AppResult<Json<Vec<AdminUser>>> {
    require(&auth)?;
    let rows: Vec<UserListRow> = sqlx::query_as(
        "SELECT u.id, u.username, u.display_name, u.avatar_url, u.email, u.created_at, u.suspended_at IS NOT NULL AS suspended,
                (SELECT count(*) FROM server_members m WHERE m.user_id = u.id) AS servers,
                (SELECT count(*) FROM messages m WHERE m.author_id = u.id AND m.deleted_at IS NULL) AS messages
         FROM users u
         WHERE u.deleted_at IS NULL
           AND (u.username ILIKE '%' || $1 || '%' OR u.display_name ILIKE '%' || $1 || '%' OR u.email ILIKE '%' || $1 || '%')
         ORDER BY u.created_at DESC
         LIMIT $2",
    )
    .bind(like(&q.q))
    .bind(ADMIN_PAGE)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(
        rows.into_iter()
            .map(|r| AdminUser {
                online: state.hub.is_online(r.id),
                is_admin: is_admin(&r.username),
                id: r.id,
                username: r.username,
                display_name: r.display_name,
                avatar_url: r.avatar_url,
                email: r.email,
                created_at: r.created_at,
                suspended: r.suspended,
                servers: r.servers,
                messages: r.messages,
            })
            .collect(),
    ))
}

/// `PUT /api/admin/users/{id}/suspend`: hesabı askıya alır; bütün oturumları kapanır.
pub async fn suspend(State(state): State<AppState>, auth: AuthUser, Path(id): Path<Uuid>) -> AppResult<StatusCode> {
    require(&auth)?;
    let username: String = sqlx::query_scalar("SELECT username FROM users WHERE id = $1 AND deleted_at IS NULL")
        .bind(id)
        .fetch_optional(&state.db)
        .await?
        .ok_or_else(|| AppError::not_found(ts!("Kullanıcı bulunamadı.", "User not found.")))?;
    if id == auth.user.id || is_admin(&username) {
        return Err(AppError::bad_request("admin", ts!("Yöneticiler askıya alınamaz.", "Administrators can't be suspended.")));
    }
    let mut tx = state.db.begin().await?;
    sqlx::query("UPDATE users SET suspended_at = COALESCE(suspended_at, now()) WHERE id = $1").bind(id).execute(&mut *tx).await?;
    sqlx::query("DELETE FROM sessions WHERE user_id = $1").bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    state.hub.close_user(id);
    tracing::info!(%username, yönetici = %auth.user.username, "hesap askıya alındı");
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/admin/users/{id}/password`: geçici şifre verir (kişi şifresini unuttuysa).
/// Bütün oturumları kapanır; yönetici şifreyi kişiye kendisi iletir.
pub async fn reset_password(State(state): State<AppState>, auth: AuthUser, Path(id): Path<Uuid>) -> AppResult<Json<TempPassword>> {
    require(&auth)?;
    let username: String = sqlx::query_scalar("SELECT username FROM users WHERE id = $1 AND deleted_at IS NULL")
        .bind(id)
        .fetch_optional(&state.db)
        .await?
        .ok_or_else(|| AppError::not_found(ts!("Kullanıcı bulunamadı.", "User not found.")))?;
    if id == auth.user.id || is_admin(&username) {
        return Err(AppError::bad_request("admin", ts!("Yöneticilerin şifresi buradan sıfırlanamaz.", "Administrators' passwords can't be reset here.")));
    }
    let temp = temp_password()?;
    let hash = crate::auth::password::hash(temp.clone()).await?;
    let mut tx = state.db.begin().await?;
    sqlx::query("UPDATE users SET password_hash = $2 WHERE id = $1").bind(id).bind(hash).execute(&mut *tx).await?;
    super::users::end_sessions(&mut tx, id, None).await?;
    tx.commit().await?;
    state.hub.close_user(id);
    crate::auth::limit::succeeded(&id.to_string());
    tracing::info!(%username, yönetici = %auth.user.username, "şifre sıfırlandı");
    Ok(Json(TempPassword { password: temp }))
}

/// Okunması kolay 12 karakterlik şifre (0/O, 1/l gibi karışanlar yok).
fn temp_password() -> AppResult<String> {
    const CHARS: &[u8] = b"abcdefghjkmnpqrstuvwxyzACDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut bytes = [0u8; 12];
    getrandom::fill(&mut bytes).map_err(AppError::internal)?;
    Ok(bytes.iter().map(|b| CHARS[*b as usize % CHARS.len()] as char).collect())
}

/// `DELETE /api/admin/users/{id}/suspend`
pub async fn unsuspend(State(state): State<AppState>, auth: AuthUser, Path(id): Path<Uuid>) -> AppResult<StatusCode> {
    require(&auth)?;
    sqlx::query("UPDATE users SET suspended_at = NULL WHERE id = $1").bind(id).execute(&state.db).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(sqlx::FromRow)]
struct ServerListRow {
    #[sqlx(flatten)]
    server: ServerRow,
    owner: String,
    members: i64,
    messages: i64,
}

/// `GET /api/admin/servers?q=`: kalabalık olan önce.
pub async fn servers(State(state): State<AppState>, auth: AuthUser, Query(q): Query<AdminQuery>) -> AppResult<Json<Vec<AdminServer>>> {
    require(&auth)?;
    let rows: Vec<ServerListRow> = sqlx::query_as(
        "SELECT s.*, o.username AS owner,
                (SELECT count(*) FROM server_members m WHERE m.server_id = s.id) AS members,
                (SELECT count(*) FROM messages m JOIN channels c ON c.id = m.channel_id WHERE c.server_id = s.id AND m.deleted_at IS NULL) AS messages
         FROM servers s JOIN users o ON o.id = s.owner_id
         WHERE s.name ILIKE '%' || $1 || '%' OR o.username ILIKE '%' || $1 || '%'
         ORDER BY members DESC, s.created_at DESC
         LIMIT $2",
    )
    .bind(like(&q.q))
    .bind(ADMIN_PAGE)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(
        rows.into_iter()
            .map(|r| AdminServer {
                server: ServerSummary { id: r.server.id, name: r.server.name.clone(), icon_url: r.server.icon_url.clone(), owner_id: r.server.owner_id },
                owner: r.owner,
                is_public: r.server.is_public,
                members: r.members,
                messages: r.messages,
                created_at: r.server.created_at,
            })
            .collect(),
    ))
}

/// `DELETE /api/admin/servers/{id}`: sunucuyu ve içindeki her şeyi siler; üyelere haber gider.
pub async fn delete_server(State(state): State<AppState>, auth: AuthUser, Path(id): Path<Uuid>) -> AppResult<StatusCode> {
    require(&auth)?;
    let server: ServerRow = sqlx::query_as("SELECT * FROM servers WHERE id = $1")
        .bind(id)
        .fetch_optional(&state.db)
        .await?
        .ok_or_else(|| AppError::not_found(ts!("Sunucu bulunamadı.", "Server not found.")))?;
    tracing::info!(yönetici = %auth.user.username, "yönetici sunucuyu siliyor");
    super::servers::remove(&state, server).await?;
    Ok(StatusCode::NO_CONTENT)
}
