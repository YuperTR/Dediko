use axum::{
    Json,
    body::Bytes,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
};
use shared::t;
use shared::ts;
use shared::{
    ABOUT_MAX, CUSTOM_STATUS_MAX, ChangePassword, DISPLAY_NAME_MAX, DeleteAccount, Me, PublicUser, ServerEvent, SessionInfo, validate_password,
    UpdateProfile, UpdateSettings, UpdateStatus,
};
use uuid::Uuid;

use crate::{
    AppState,
    auth::{AuthUser, limit, password},
    db::{social, users::UserRow},
    error::{AppError, AppResult, check_len},
    routes::ws::broadcast_presence,
    uploads,
};

/// Kullanıcı değiştiğinde: kendi diğer sekmelerine `MeUpdated`, profil
/// değiştiyse onu görebilen herkese `UserUpdated`.
async fn notify(state: &AppState, user: &UserRow, profile_changed: bool) {
    state.hub.send_to_user(user.id, &ServerEvent::MeUpdated(user.to_me()));
    if profile_changed {
        state
            .hub
            .send_to_related(&state.db, user.id, &ServerEvent::UserUpdated(user.to_public(&state.hub)))
            .await;
    }
}

/// `GET /api/users/me`
pub async fn me(auth: AuthUser) -> Json<Me> {
    Json(auth.user.to_me())
}

/// `GET /api/users/{id}`: başka bir kullanıcının herkese açık profili.
pub async fn get_user(
    State(state): State<AppState>,
    _auth: AuthUser,
    Path(id): Path<Uuid>,
) -> AppResult<Json<PublicUser>> {
    let user = UserRow::find(&state.db, id)
        .await?
        .ok_or_else(|| AppError::not_found(ts!("Kullanıcı bulunamadı.", "User not found.")))?;
    Ok(Json(user.to_public(&state.hub)))
}

/// `PATCH /api/users/me`: görünen ad ve hakkında yazısı.
pub async fn update_profile(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(req): Json<UpdateProfile>,
) -> AppResult<Json<Me>> {
    // display_name: None = değiştirme, Some("") = sil, Some(x) = x yap
    let display_name = req.display_name.map(|s| {
        let s = s.trim().to_owned();
        (!s.is_empty()).then_some(s)
    });
    if let Some(Some(name)) = &display_name {
        check_len(name, DISPLAY_NAME_MAX, ts!("Görünen ad", "Display name"))?;
    }
    let about = req.about.map(|s| s.trim().to_owned());
    if let Some(about) = &about {
        check_len(about, ABOUT_MAX, ts!("Hakkında yazısı", "About text"))?;
    }

    let user: UserRow = sqlx::query_as(
        "UPDATE users SET
            display_name = CASE WHEN $2 THEN $3 ELSE display_name END,
            about        = COALESCE($4, about)
         WHERE id = $1 RETURNING *",
    )
    .bind(auth.user.id)
    .bind(display_name.is_some())
    .bind(display_name.flatten())
    .bind(about)
    .fetch_one(&state.db)
    .await?;
    notify(&state, &user, true).await;
    Ok(Json(user.to_me()))
}

/// `PUT /api/users/me/status`
pub async fn update_status(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(req): Json<UpdateStatus>,
) -> AppResult<Json<Me>> {
    let custom = req
        .custom_status
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty());
    if let Some(custom) = &custom {
        check_len(custom, CUSTOM_STATUS_MAX, ts!("Özel durum", "Custom status"))?;
    }

    let user: UserRow =
        sqlx::query_as("UPDATE users SET status = $2, custom_status = $3 WHERE id = $1 RETURNING *")
            .bind(auth.user.id)
            .bind(req.status.as_str())
            .bind(custom)
            .fetch_one(&state.db)
            .await?;
    notify(&state, &user, false).await;
    broadcast_presence(&state, &user).await;
    Ok(Json(user.to_me()))
}

/// `PATCH /api/users/me/settings`: düzen, tema, görünüm ve gizlilik ayarları.
pub async fn update_settings(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(req): Json<UpdateSettings>,
) -> AppResult<Json<Me>> {
    if let Some(scale) = req.font_scale {
        if !(0.75..=1.5).contains(&scale) {
            return Err(AppError::bad_request("invalid_font_scale", ts!("Yazı boyutu %75 ile %150 arasında olmalı.", "Font size must be between 75% and 150%.")));
        }
    }
    if let Some(locale) = &req.locale {
        if !["tr", "en"].contains(&locale.as_str()) {
            return Err(AppError::bad_request("invalid_locale", ts!("Desteklenen diller: tr, en.", "Supported languages: tr, en.")));
        }
    }

    let user: UserRow = sqlx::query_as(
        "UPDATE users SET
            layout             = COALESCE($2, layout),
            theme              = COALESCE($3, theme),
            font_scale         = COALESCE($4, font_scale),
            density            = COALESCE($5, density),
            locale             = COALESCE($6, locale),
            show_typing        = COALESCE($7, show_typing),
            send_read_receipts = COALESCE($8, send_read_receipts),
            notify_level       = COALESCE($9, notify_level)
         WHERE id = $1 RETURNING *",
    )
    .bind(auth.user.id)
    .bind(req.layout.map(|v| v.as_str()))
    .bind(req.theme.map(|v| v.as_str()))
    .bind(req.font_scale)
    .bind(req.density.map(|v| v.as_str()))
    .bind(req.locale)
    .bind(req.show_typing)
    .bind(req.send_read_receipts)
    .bind(req.notify_level.map(|v| v.as_str()))
    .fetch_one(&state.db)
    .await?;
    notify(&state, &user, false).await;
    Ok(Json(user.to_me()))
}

/// `PUT /api/users/me/avatar`: gövde resmin kendisi, `Content-Type` resim türü.
pub async fn upload_avatar(
    State(state): State<AppState>,
    auth: AuthUser,
    headers: HeaderMap,
    body: Bytes,
) -> AppResult<Json<Me>> {
    let url = uploads::save_image(&state, "avatars", &headers, &body).await?;
    let user: UserRow = sqlx::query_as("UPDATE users SET avatar_url = $2 WHERE id = $1 RETURNING *")
        .bind(auth.user.id)
        .bind(url)
        .fetch_one(&state.db)
        .await?;
    uploads::remove(&state, auth.user.avatar_url.as_deref()).await;
    notify(&state, &user, true).await;
    Ok(Json(user.to_me()))
}

/// `DELETE /api/users/me/avatar`
pub async fn delete_avatar(State(state): State<AppState>, auth: AuthUser) -> AppResult<Json<Me>> {
    let user: UserRow = sqlx::query_as("UPDATE users SET avatar_url = NULL WHERE id = $1 RETURNING *")
        .bind(auth.user.id)
        .fetch_one(&state.db)
        .await?;
    uploads::remove(&state, auth.user.avatar_url.as_deref()).await;
    notify(&state, &user, true).await;
    Ok(Json(user.to_me()))
}

/// `POST /api/users/me/delete`: hesabı kalıcı olarak siler. Yazdığı mesajlar
/// "Silinmiş kullanıcı" adıyla kalır; kişisel bilgilerin hepsi silinir.
pub async fn delete_account(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(req): Json<DeleteAccount>,
) -> AppResult<StatusCode> {
    let me = auth.user.id;
    if !password::verify(req.password, auth.user.password_hash.clone()).await? {
        return Err(AppError::bad_request("wrong_password", ts!("Şifre hatalı.", "Wrong password.")));
    }
    let owned: Vec<String> =
        sqlx::query_scalar("SELECT name FROM servers WHERE owner_id = $1 ORDER BY name").bind(me).fetch_all(&state.db).await?;
    if !owned.is_empty() {
        let names = owned.join(", ");
        return Err(AppError::conflict("owns_servers", t!("Önce sahibi olduğun sunucuları silmelisin: {names}", "Delete the servers you own first: {names}")));
    }
    let servers: Vec<Uuid> =
        sqlx::query_scalar("SELECT server_id FROM server_members WHERE user_id = $1").bind(me).fetch_all(&state.db).await?;
    let friends: Vec<Uuid> = sqlx::query_scalar("SELECT CASE WHEN user_a = $1 THEN user_b ELSE user_a END FROM friendships WHERE $1 IN (user_a, user_b)")
        .bind(me)
        .fetch_all(&state.db)
        .await?;
    // Gruplardan normal yoldan ayrılır: yönetim devredilir, kalanlar haber alır.
    for group in social::group_ids(&state.db, me).await? {
        super::groups::remove(State(state.clone()), AuthUser { user: auth.user.clone(), session_id: auth.session_id }, Path((group, me))).await?;
    }

    let mut tx = state.db.begin().await?;
    let user: UserRow = sqlx::query_as(
        "UPDATE users SET username = $2 || substr(replace(id::text, '-', ''), 1, 12), email = id::text || '@silindi',
            password_hash = '', display_name = $3, avatar_url = NULL, about = '', custom_status = NULL,
            status = 'invisible', deleted_at = now()
         WHERE id = $1 RETURNING *",
    )
    .bind(me)
    .bind(shared::DELETED_PREFIX)
    .bind(shared::DELETED_NAME)
    .fetch_one(&mut *tx)
    .await?;
    for sql in [
        "DELETE FROM sessions WHERE user_id = $1",
        "DELETE FROM server_members WHERE user_id = $1",
        "DELETE FROM friendships WHERE $1 IN (user_a, user_b)",
        "DELETE FROM blocks WHERE $1 IN (blocker_id, blocked_id)",
        "DELETE FROM bookmarks WHERE user_id = $1",
        "DELETE FROM read_states WHERE user_id = $1",
        "DELETE FROM notification_overrides WHERE user_id = $1",
        "DELETE FROM reactions WHERE user_id = $1",
        "DELETE FROM poll_votes WHERE user_id = $1",
        "DELETE FROM attachments WHERE uploader_id = $1 AND message_id IS NULL",
        "DELETE FROM invites WHERE created_by = $1",
    ] {
        sqlx::query(sql).bind(me).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    uploads::remove(&state, auth.user.avatar_url.as_deref()).await;

    state.hub.close_user(me);
    for server_id in servers {
        state.hub.send_to_server(&state.db, server_id, &ServerEvent::MemberLeft { server_id, user_id: me }).await;
        // Eski mesajlardaki adı da değişsin.
        state.hub.send_to_server(&state.db, server_id, &ServerEvent::UserUpdated(user.to_public(&state.hub))).await;
    }
    state.hub.send_to(&friends, &ServerEvent::RelationRemoved { user_id: me });
    state.hub.send_to_related(&state.db, me, &ServerEvent::UserUpdated(user.to_public(&state.hub))).await;
    tracing::info!("bir hesap silindi");
    Ok(StatusCode::NO_CONTENT)
}

/// `PUT /api/users/me/password`: şifreyi değiştirir; diğer cihazlardaki oturumlar kapanır.
pub async fn change_password(State(state): State<AppState>, auth: AuthUser, Json(req): Json<ChangePassword>) -> AppResult<StatusCode> {
    let key = auth.user.id.to_string();
    limit::check(&key)?;
    if !password::verify(req.current, auth.user.password_hash.clone()).await? {
        limit::failed(&key);
        return Err(AppError::bad_request("wrong_password", ts!("Şimdiki şifre hatalı.", "Your current password is wrong.")));
    }
    limit::succeeded(&key);
    validate_password(&req.new).map_err(|m| AppError::bad_request("invalid_password", m))?;
    let hash = password::hash(req.new).await?;
    let mut tx = state.db.begin().await?;
    sqlx::query("UPDATE users SET password_hash = $2 WHERE id = $1").bind(auth.user.id).bind(hash).execute(&mut *tx).await?;
    let others = end_sessions(&mut tx, auth.user.id, Some(auth.session_id)).await?;
    tx.commit().await?;
    close_sessions(&state, auth.user.id, &others);
    tracing::info!(user = %auth.user.username, kapanan = others.len(), "şifre değişti");
    Ok(StatusCode::NO_CONTENT)
}

/// Kullanıcının oturumlarını (`keep` hariç) siler; silinenlerin id'leri.
pub async fn end_sessions(tx: &mut sqlx::PgConnection, user: Uuid, keep: Option<Uuid>) -> AppResult<Vec<Uuid>> {
    Ok(sqlx::query_scalar("DELETE FROM sessions WHERE user_id = $1 AND id IS DISTINCT FROM $2 RETURNING id")
        .bind(user)
        .bind(keep)
        .fetch_all(tx)
        .await?)
}

/// Silinen oturumların açık sekmeleri de kapansın.
pub fn close_sessions(state: &AppState, user: Uuid, sessions: &[Uuid]) {
    for id in sessions {
        state.hub.close_session(user, *id);
    }
}

#[derive(sqlx::FromRow)]
struct SessionRow {
    id: Uuid,
    device: Option<String>,
    created_at: chrono::DateTime<chrono::Utc>,
    last_seen: chrono::DateTime<chrono::Utc>,
}

/// `GET /api/users/me/sessions`: açık oturumlarım, son kullanılan en üstte.
pub async fn sessions(State(state): State<AppState>, auth: AuthUser) -> AppResult<Json<Vec<SessionInfo>>> {
    let rows: Vec<SessionRow> = sqlx::query_as(
        "SELECT id, device, created_at, last_seen FROM sessions WHERE user_id = $1 AND expires_at > now() ORDER BY last_seen DESC",
    )
    .bind(auth.user.id)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(
        rows.into_iter()
            .map(|r| SessionInfo { id: r.id, device: r.device, created_at: r.created_at, last_seen: r.last_seen, current: r.id == auth.session_id })
            .collect(),
    ))
}

/// `DELETE /api/users/me/sessions/{id}`: o cihazdan çıkış yapar.
pub async fn end_session(State(state): State<AppState>, auth: AuthUser, Path(id): Path<Uuid>) -> AppResult<StatusCode> {
    let done = sqlx::query("DELETE FROM sessions WHERE id = $1 AND user_id = $2").bind(id).bind(auth.user.id).execute(&state.db).await?;
    if done.rows_affected() == 0 {
        return Err(AppError::not_found(ts!("Oturum bulunamadı.", "Session not found.")));
    }
    state.hub.close_session(auth.user.id, id);
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/users/me/sessions/others`: bu cihaz dışındaki her yerden çıkış.
pub async fn end_other_sessions(State(state): State<AppState>, auth: AuthUser) -> AppResult<StatusCode> {
    let mut conn = state.db.acquire().await?;
    let others = end_sessions(&mut conn, auth.user.id, Some(auth.session_id)).await?;
    close_sessions(&state, auth.user.id, &others);
    Ok(StatusCode::NO_CONTENT)
}
