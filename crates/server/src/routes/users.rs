use axum::{
    Json,
    body::Bytes,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
};
use shared::{
    ABOUT_MAX, AVATAR_MAX_BYTES, CUSTOM_STATUS_MAX, DISPLAY_NAME_MAX, Me, PublicUser,
    UpdateProfile, UpdateSettings, UpdateStatus,
};
use uuid::Uuid;

use crate::{
    AppState,
    auth::AuthUser,
    db::users::UserRow,
    error::{AppError, AppResult},
};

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
    Ok(Json(user.to_public()))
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
    Ok(Json(user.to_me()))
}

/// `PUT /api/users/me/avatar`: gövde resmin kendisi, `Content-Type` resim türü.
pub async fn upload_avatar(
    State(state): State<AppState>,
    auth: AuthUser,
    headers: HeaderMap,
    body: Bytes,
) -> AppResult<Json<Me>> {
    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    let ext = image_extension(content_type, &body).ok_or_else(|| {
        AppError::bad_request("invalid_image", "Sadece PNG, JPEG, WebP ya da GIF yüklenebilir.")
    })?;
    if body.len() > AVATAR_MAX_BYTES {
        return Err(AppError::new(StatusCode::PAYLOAD_TOO_LARGE, "too_large", "Resim en fazla 5 MB olabilir."));
    }

    let dir = state.config.upload_dir.join("avatars");
    tokio::fs::create_dir_all(&dir).await?;
    let file_name = format!("{}.{ext}", Uuid::new_v4());
    tokio::fs::write(dir.join(&file_name), &body).await?;

    let user: UserRow = sqlx::query_as("UPDATE users SET avatar_url = $2 WHERE id = $1 RETURNING *")
        .bind(auth.user.id)
        .bind(format!("/uploads/avatars/{file_name}"))
        .fetch_one(&state.db)
        .await?;

    remove_old_avatar(&state, auth.user.avatar_url.as_deref()).await;
    Ok(Json(user.to_me()))
}

/// `DELETE /api/users/me/avatar`
pub async fn delete_avatar(State(state): State<AppState>, auth: AuthUser) -> AppResult<Json<Me>> {
    let user: UserRow = sqlx::query_as("UPDATE users SET avatar_url = NULL WHERE id = $1 RETURNING *")
        .bind(auth.user.id)
        .fetch_one(&state.db)
        .await?;
    remove_old_avatar(&state, auth.user.avatar_url.as_deref()).await;
    Ok(Json(user.to_me()))
}

async fn remove_old_avatar(state: &AppState, old_url: Option<&str>) {
    let Some(name) = old_url.and_then(|u| u.strip_prefix("/uploads/avatars/")) else {
        return;
    };
    // Sadece kendi ürettiğimiz dosya adları (uuid.uzantı); yol enjeksiyonuna karşı.
    if name.contains('/') || name.contains("..") {
        return;
    }
    let _ = tokio::fs::remove_file(state.config.upload_dir.join("avatars").join(name)).await;
}

/// Hem `Content-Type`'ı hem de dosyanın ilk baytlarını kontrol eder;
/// uzantısı resim olan ama içi başka bir şey olan dosyalar reddedilir.
fn image_extension(content_type: &str, data: &[u8]) -> Option<&'static str> {
    let (ext, ok) = match content_type {
        "image/png" => ("png", data.starts_with(b"\x89PNG\r\n\x1a\n")),
        "image/jpeg" => ("jpg", data.starts_with(&[0xFF, 0xD8, 0xFF])),
        "image/gif" => ("gif", data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a")),
        "image/webp" => ("webp", data.len() > 12 && &data[..4] == b"RIFF" && &data[8..12] == b"WEBP"),
        _ => return None,
    };
    ok.then_some(ext)
}

fn check_len(value: &str, max: usize, field: &str) -> AppResult<()> {
    if value.chars().count() > max {
        return Err(AppError::bad_request("too_long", format!("{field} en fazla {max} karakter olabilir.")));
    }
    Ok(())
}
