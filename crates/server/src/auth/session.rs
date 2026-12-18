use axum_extra::extract::cookie::{Cookie, SameSite};
use chrono::{Duration, Utc};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use uuid::Uuid;

use crate::error::{AppError, AppResult};

pub const COOKIE_NAME: &str = "dediko_session";
pub const SESSION_DAYS: i64 = 30;

/// Rastgele 32 baytlık oturum token'ı (64 karakter hex).
/// Token'ın kendisi sadece kullanıcıya verilir; veritabanında SHA-256 hash'i tutulur.
/// Böylece veritabanı sızsa bile oturumlar ele geçirilemez.
fn new_token() -> AppResult<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(AppError::internal)?;
    Ok(to_hex(&bytes))
}

pub fn hash_token(token: &str) -> String {
    to_hex(&Sha256::digest(token.as_bytes()))
}

fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Yeni oturum açar ve token'ı döndürür.
pub async fn create(db: &PgPool, user_id: Uuid, device: Option<String>) -> AppResult<String> {
    let token = new_token()?;
    sqlx::query(
        "INSERT INTO sessions (user_id, token_hash, device, expires_at) VALUES ($1, $2, $3, $4)",
    )
    .bind(user_id)
    .bind(hash_token(&token))
    .bind(device)
    .bind(Utc::now() + Duration::days(SESSION_DAYS))
    .execute(db)
    .await?;
    Ok(token)
}

pub async fn delete(db: &PgPool, session_id: Uuid) -> AppResult<()> {
    sqlx::query("DELETE FROM sessions WHERE id = $1")
        .bind(session_id)
        .execute(db)
        .await?;
    Ok(())
}

/// Tarayıcıya gönderilecek oturum çerezi. HttpOnly: JavaScript okuyamaz.
pub fn cookie(token: String, secure: bool) -> Cookie<'static> {
    Cookie::build((COOKIE_NAME, token))
        .http_only(true)
        .secure(secure)
        .same_site(SameSite::Lax)
        .path("/")
        .max_age(time::Duration::days(SESSION_DAYS))
        .build()
}

/// Çıkışta çerezi silmek için kullanılan boş çerez.
pub fn removal_cookie() -> Cookie<'static> {
    Cookie::build((COOKIE_NAME, "")).path("/").build()
}
