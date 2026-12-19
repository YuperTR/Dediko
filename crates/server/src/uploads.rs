//! Yüklenen dosyalar. Avatar ve sunucu ikonları herkese açık adreslerden
//! (`/uploads/...`) sunulur. Mesajlara eklenen dosyalar `files/` klasöründedir ve
//! sadece mesajı görebilenlere, `routes::attachments` üzerinden verilir.

use shared::ts;
use std::{collections::HashSet, path::PathBuf};

use axum::{
    body::Bytes,
    http::{HeaderMap, StatusCode, header},
};
use shared::AVATAR_MAX_BYTES;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    AppState,
    config::Config,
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
        AppError::bad_request("invalid_image", ts!("Sadece PNG, JPEG, WebP ya da GIF yüklenebilir.", "Only PNG, JPEG, WebP or GIF can be uploaded."))
    })?;
    if body.len() > AVATAR_MAX_BYTES {
        return Err(AppError::new(StatusCode::PAYLOAD_TOO_LARGE, "too_large", ts!("Resim en fazla 5 MB olabilir.", "Images can be at most 5 MB.")));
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
pub fn image_extension(content_type: &str, data: &[u8]) -> Option<&'static str> {
    let (ext, ok) = match content_type {
        "image/png" => ("png", data.starts_with(b"\x89PNG\r\n\x1a\n")),
        "image/jpeg" => ("jpg", data.starts_with(&[0xFF, 0xD8, 0xFF])),
        "image/gif" => ("gif", data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a")),
        "image/webp" => ("webp", data.len() > 12 && &data[..4] == b"RIFF" && &data[8..12] == b"WEBP"),
        _ => return None,
    };
    ok.then_some(ext)
}

/// Mesaj dosyasının diskteki yeri.
pub fn file_path(config: &Config, id: Uuid) -> PathBuf {
    config.upload_dir.join("files").join(id.to_string())
}

pub async fn remove_file(config: &Config, id: Uuid) {
    let _ = tokio::fs::remove_file(file_path(config, id)).await;
}

/// Sunucu açılırken: yüklenip bir günden uzun süre gönderilmemiş dosyaları ve
/// kaydı kalmamış (ör. kanalı silinmiş) dosyaları diskten temizler.
pub async fn sweep(db: &PgPool, config: &Config) -> anyhow::Result<()> {
    sqlx::query("DELETE FROM attachments WHERE message_id IS NULL AND created_at < now() - interval '1 day'")
        .execute(db)
        .await?;
    let known: HashSet<Uuid> = sqlx::query_scalar("SELECT id FROM attachments").fetch_all(db).await?.into_iter().collect();
    let dir = config.upload_dir.join("files");
    tokio::fs::create_dir_all(&dir).await?;
    let mut entries = tokio::fs::read_dir(&dir).await?;
    while let Some(entry) = entries.next_entry().await? {
        // Adı uuid olmayan dosyalar bize ait değildir; dokunma.
        let id = entry.file_name().to_str().and_then(|n| Uuid::parse_str(n).ok());
        if let Some(id) = id.filter(|id| !known.contains(id)) {
            remove_file(config, id).await;
        }
    }
    Ok(())
}
