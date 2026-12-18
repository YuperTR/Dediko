//! Yüklenen resimler (avatar, sunucu ikonu). 9. günde genel dosya
//! yüklemesi de buraya eklenecek.

use axum::{
    body::Bytes,
    http::{HeaderMap, StatusCode, header},
};
use shared::AVATAR_MAX_BYTES;
use uuid::Uuid;

use crate::{
    AppState,
    error::{AppError, AppResult},
};

/// Resmi `uploads/{folder}/` altına kaydeder ve herkese açık adresini
/// (`/uploads/{folder}/{uuid}.{uzantı}`) döndürür.
pub async fn save_image(state: &AppState, folder: &str, headers: &HeaderMap, body: &Bytes) -> AppResult<String> {
    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    let ext = image_extension(content_type, body).ok_or_else(|| {
        AppError::bad_request("invalid_image", "Sadece PNG, JPEG, WebP ya da GIF yüklenebilir.")
    })?;
    if body.len() > AVATAR_MAX_BYTES {
        return Err(AppError::new(StatusCode::PAYLOAD_TOO_LARGE, "too_large", "Resim en fazla 5 MB olabilir."));
    }

    let dir = state.config.upload_dir.join(folder);
    tokio::fs::create_dir_all(&dir).await?;
    let file_name = format!("{}.{ext}", Uuid::new_v4());
    tokio::fs::write(dir.join(&file_name), body).await?;
    Ok(format!("/uploads/{folder}/{file_name}"))
}

/// `save_image` ile kaydedilmiş bir dosyayı siler. Hata olursa sessizce geçer:
/// eski bir dosyanın silinememesi isteği başarısız saymak için yeterli değil.
pub async fn remove(state: &AppState, url: Option<&str>) {
    let Some(rel) = url.and_then(|u| u.strip_prefix("/uploads/")) else {
        return;
    };
    // Sadece "klasör/uuid.uzantı" biçimi; yol enjeksiyonuna karşı.
    if rel.contains("..") || rel.matches('/').count() != 1 {
        return;
    }
    let _ = tokio::fs::remove_file(state.config.upload_dir.join(rel)).await;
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
