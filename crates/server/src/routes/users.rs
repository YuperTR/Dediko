use axum::{
    Json,
    body::Bytes,
    extract::{Path, State},
    http::HeaderMap,
};
use shared::{
    ABOUT_MAX, CUSTOM_STATUS_MAX, ServerEvent, DISPLAY_NAME_MAX, Me, PublicUser,
    UpdateProfile, UpdateSettings, UpdateStatus,
};
use uuid::Uuid;

use crate::{
    AppState,
    auth::AuthUser,
    db::users::UserRow,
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
        .ok_or_else(|| AppError::not_found("Kullanıcı bulunamadı."))?;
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
        check_len(name, DISPLAY_NAME_MAX, "Görünen ad")?;
    }
    let about = req.about.map(|s| s.trim().to_owned());
    if let Some(about) = &about {
        check_len(about, ABOUT_MAX, "Hakkında yazısı")?;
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
        check_len(custom, CUSTOM_STATUS_MAX, "Özel durum")?;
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
            return Err(AppError::bad_request("invalid_font_scale", "Yazı boyutu %75 ile %150 arasında olmalı."));
        }
    }
    if let Some(locale) = &req.locale {
        if !["tr", "en"].contains(&locale.as_str()) {
            return Err(AppError::bad_request("invalid_locale", "Desteklenen diller: tr, en."));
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
            send_read_receipts = COALESCE($8, send_read_receipts)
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
