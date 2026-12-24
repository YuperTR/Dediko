use axum::{
    extract::FromRequestParts,
    http::{header, request::Parts},
};
use axum_extra::extract::CookieJar;
use uuid::Uuid;

use super::session::{COOKIE_NAME, hash_token};
use crate::{AppState, db::users::UserRow, error::AppError};

/// Giriş yapmış kullanıcı. Handler parametrelerine eklenince oturum
/// kontrolü otomatik yapılır; oturum yoksa istek 401 ile reddedilir.
///
/// Token önce çerezden (web), yoksa `Authorization: Bearer` başlığından
/// (2. dönemde masaüstü ve mobil) okunur.
pub struct AuthUser {
    pub user: UserRow,
    pub session_id: Uuid,
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        let jar = CookieJar::from_headers(&parts.headers);
        let token = jar
            .get(COOKIE_NAME)
            .map(|c| c.value().to_owned())
            .or_else(|| {
                parts
                    .headers
                    .get(header::AUTHORIZATION)
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.strip_prefix("Bearer "))
                    .map(str::to_owned)
            })
            .ok_or_else(AppError::unauthorized)?;

        let (session_id, user_id): (Uuid, Uuid) = sqlx::query_as(
            "UPDATE sessions SET last_seen = now()
             WHERE token_hash = $1 AND expires_at > now()
             RETURNING id, user_id",
        )
        .bind(hash_token(&token))
        .fetch_optional(&state.db)
        .await?
        .ok_or_else(AppError::unauthorized)?;

        let user = UserRow::find(&state.db, user_id)
            .await?
            .filter(|u| u.suspended_at.is_none())
            .ok_or_else(AppError::unauthorized)?;

        Ok(AuthUser { user, session_id })
    }
}
