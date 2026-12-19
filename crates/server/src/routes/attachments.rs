//! Mesajlara eklenen dosyalar: önce yüklenir, sonra mesajla birlikte gönderilir.

use shared::ts;
use axum::{
    Json,
    body::Bytes,
    extract::{Path, Query, Request, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use shared::{ATTACHMENT_MAX_BYTES, Attachment, UploadQuery, VoiceNote};
use tower_http::services::ServeFile;
use uuid::Uuid;

use super::messages::place_for_user;
use crate::{
    AppState,
    auth::AuthUser,
    db::messages::{self, AttachmentRow},
    error::{AppError, AppResult},
    uploads,
};

/// Tarayıcının sayfada oynatmasına izin verilen türler. Resimler ayrıca içeriğinden
/// doğrulanır. Geri kalan her şey (HTML ve SVG dahil) sadece indirilir.
const PLAYABLE: &[&str] = &[
    "video/mp4", "video/webm", "video/ogg", "video/quicktime", "audio/mpeg", "audio/mp4", "audio/ogg", "audio/wav",
    "audio/x-wav", "audio/webm", "audio/flac", "audio/aac",
];

fn clean_name(name: &str) -> String {
    let name: String = name.rsplit(['/', '\\']).next().unwrap_or_default().chars().filter(|c| !c.is_control()).collect();
    let name = name.trim();
    if name.is_empty() {
        return "dosya".into();
    }
    // Uzunsa sonundaki uzantı kalsın.
    let len = name.chars().count();
    name.chars().skip(len.saturating_sub(150)).collect()
}

/// `POST /api/attachments?name=...`
pub async fn upload(
    State(state): State<AppState>,
    auth: AuthUser,
    Query(q): Query<UploadQuery>,
    headers: HeaderMap,
    body: Bytes,
) -> AppResult<(StatusCode, Json<Attachment>)> {
    if body.is_empty() {
        return Err(AppError::bad_request("empty_file", ts!("Dosya boş.", "The file is empty.")));
    }
    if body.len() > ATTACHMENT_MAX_BYTES {
        return Err(AppError::new(StatusCode::PAYLOAD_TOO_LARGE, "too_large", ts!("Dosya en fazla 25 MB olabilir.", "Files can be at most 25 MB.")));
    }
    let declared = headers.get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or_default();
    let declared = declared.split(';').next().unwrap_or_default().trim().to_ascii_lowercase();
    let is_image = uploads::image_extension(&declared, &body).is_some();
    let content_type = if is_image || PLAYABLE.contains(&declared.as_str()) { declared.as_str() } else { "application/octet-stream" };
    let size = is_image.then(|| imagesize::blob_size(&body).ok()).flatten();

    let voice = q.voice_ms.zip(q.voice_wave).map(|(ms, wave)| VoiceNote { ms, wave });
    if voice.as_ref().is_some_and(|v| !v.is_valid() || !content_type.starts_with("audio/")) {
        return Err(AppError::bad_request("invalid_voice", ts!("Geçersiz sesli mesaj.", "Invalid voice message.")));
    }

    let id = Uuid::new_v4();
    tokio::fs::write(uploads::file_path(&state.config, id), &body).await?;
    let row: Result<AttachmentRow, _> = sqlx::query_as(
        "INSERT INTO attachments (id, uploader_id, name, content_type, size, width, height, voice_ms, voice_wave)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) RETURNING *",
    )
    .bind(id)
    .bind(auth.user.id)
    .bind(clean_name(&q.name))
    .bind(content_type)
    .bind(body.len() as i64)
    .bind(size.and_then(|s| i32::try_from(s.width).ok()))
    .bind(size.and_then(|s| i32::try_from(s.height).ok()))
    .bind(voice.as_ref().map(|v| v.ms))
    .bind(voice.as_ref().map(|v| &v.wave))
    .fetch_one(&state.db)
    .await;
    match row {
        Ok(row) => Ok((StatusCode::CREATED, Json(row.into_api()))),
        Err(e) => {
            uploads::remove_file(&state.config, id).await;
            Err(e.into())
        }
    }
}

/// `GET /api/attachments/{id}`: mesajı görebilenler (gönderilmediyse sadece yükleyen).
pub async fn download(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    req: Request,
) -> AppResult<Response> {
    let not_found = || AppError::not_found(ts!("Dosya bulunamadı.", "File not found."));
    let row: AttachmentRow = sqlx::query_as("SELECT * FROM attachments WHERE id = $1")
        .bind(id)
        .fetch_optional(&state.db)
        .await?
        .ok_or_else(not_found)?;
    match row.message_id {
        Some(message_id) => {
            let message = messages::find_row(&state.db, message_id).await?.ok_or_else(not_found)?;
            place_for_user(&state, message.channel_id, auth.user.id).await.map_err(|_| not_found())?;
        }
        None if row.uploader_id != auth.user.id => return Err(not_found()),
        None => {}
    }

    // ServeFile, videoda ileri sarma için gereken parça (Range) isteklerini de karşılar.
    let mut res = ServeFile::new(uploads::file_path(&state.config, id)).try_call(req).await?.into_response();
    let inline = row.content_type != "application/octet-stream";
    let disposition = format!("{}; filename*=UTF-8''{}", if inline { "inline" } else { "attachment" }, percent_encode(&row.name));
    let headers = res.headers_mut();
    let value = |s: &str| HeaderValue::from_str(s).map_err(AppError::internal);
    headers.insert(header::CONTENT_TYPE, value(&row.content_type)?);
    headers.insert(header::CONTENT_DISPOSITION, value(&disposition)?);
    // Tarayıcı türü kendisi tahmin etmesin; dosya hiçbir koşulda sayfa gibi çalışmasın.
    headers.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, max-age=86400"));
    Ok(res)
}

/// `DELETE /api/attachments/{id}`: henüz gönderilmemiş dosyayı siler.
pub async fn delete(State(state): State<AppState>, auth: AuthUser, Path(id): Path<Uuid>) -> AppResult<StatusCode> {
    let done = sqlx::query("DELETE FROM attachments WHERE id = $1 AND uploader_id = $2 AND message_id IS NULL")
        .bind(id)
        .bind(auth.user.id)
        .execute(&state.db)
        .await?;
    if done.rows_affected() == 0 {
        return Err(AppError::not_found(ts!("Dosya bulunamadı.", "File not found.")));
    }
    uploads::remove_file(&state.config, id).await;
    Ok(StatusCode::NO_CONTENT)
}

fn percent_encode(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-._".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(clean_name("../../etc/passwd"), "passwd");
        assert_eq!(clean_name("C:\\x\\ödev 1.pdf"), "ödev 1.pdf");
        assert_eq!(clean_name("a\r\nb"), "ab");
        assert_eq!(clean_name(" / "), "dosya");
        assert!(clean_name(&format!("{}.png", "a".repeat(400))).ends_with(".png"));
        assert_eq!(percent_encode("ö \"1.pdf"), "%C3%B6%20%221.pdf");
    }
}
