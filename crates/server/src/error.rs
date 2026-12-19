use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use shared::t;
use shared::ts;
use shared::ApiError;

/// Handler'ların döndürdüğü hata. JSON olarak `ApiError` biçiminde gönderilir.
#[derive(Debug)]
pub struct AppError {
    pub status: StatusCode,
    pub code: &'static str,
    pub message: String,
}

pub type AppResult<T> = Result<T, AppError>;

impl AppError {
    pub fn new(status: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        Self { status, code, message: message.into() }
    }

    pub fn bad_request(code: &'static str, message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, code, message)
    }

    pub fn unauthorized() -> Self {
        Self::new(StatusCode::UNAUTHORIZED, "unauthorized", ts!("Oturum açmanız gerekiyor.", "You need to log in."))
    }

    pub fn forbidden(message: impl Into<String>) -> Self {
        Self::new(StatusCode::FORBIDDEN, "forbidden", message)
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_FOUND, "not_found", message)
    }

    pub fn conflict(code: &'static str, message: impl Into<String>) -> Self {
        Self::new(StatusCode::CONFLICT, code, message)
    }

    /// Beklenmeyen hata: ayrıntı loglanır, kullanıcıya genel bir mesaj gider.
    pub fn internal(err: impl std::fmt::Display) -> Self {
        tracing::error!("iç hata: {err}");
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, "internal", ts!("Sunucuda bir hata oluştu.", "Something went wrong on the server."))
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let body = ApiError { code: self.code.into(), message: self.message };
        (self.status, Json(body)).into_response()
    }
}

impl From<sqlx::Error> for AppError {
    fn from(err: sqlx::Error) -> Self {
        Self::internal(err)
    }
}

impl From<std::io::Error> for AppError {
    fn from(err: std::io::Error) -> Self {
        Self::internal(err)
    }
}

/// Metin uzunluğu (karakter sayısı) kontrolü.
pub fn check_len(value: &str, max: usize, field: &str) -> AppResult<()> {
    if value.chars().count() > max {
        return Err(AppError::bad_request("too_long", t!("{field} en fazla {max} karakter olabilir.", "{field} can be at most {max} characters.")));
    }
    Ok(())
}
