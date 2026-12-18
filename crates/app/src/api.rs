//! Sunucuyla konuşan istemci. Tüm düzenler bunu kullanır.

use reqwest::{Method, RequestBuilder};
use serde::{Serialize, de::DeserializeOwned};
use shared::{
    ApiError, LoginRequest, Me, RegisterRequest, UpdateProfile, UpdateSettings,
    UpdateStatus,
};

/// Sunucunun adresi. Derleme sırasında `DEDIKO_API` ile değiştirilebilir.
pub const API_BASE: &str = match option_env!("DEDIKO_API") {
    Some(url) => url,
    None => "http://localhost:3000",
};

pub type ApiResult<T> = Result<T, ApiError>;

/// Sunucudaki bir dosyanın (ör. `/uploads/avatars/x.png`) tam adresi.
pub fn asset_url(path: &str) -> String {
    format!("{API_BASE}{path}")
}

fn request(method: Method, path: &str) -> RequestBuilder {
    let builder = reqwest::Client::new().request(method, format!("{API_BASE}/api{path}"));
    // Arayüz ile sunucu farklı portlarda; oturum çerezinin gönderilmesi için gerekli.
    #[cfg(target_arch = "wasm32")]
    let builder = builder.fetch_credentials_include();
    builder
}

fn network_error(err: reqwest::Error) -> ApiError {
    ApiError {
        code: "network".into(),
        message: format!("Sunucuya ulaşılamadı ({err})."),
    }
}

async fn send_raw(builder: RequestBuilder) -> ApiResult<reqwest::Response> {
    let res = builder.send().await.map_err(network_error)?;
    if res.status().is_success() {
        return Ok(res);
    }
    let status = res.status();
    Err(res.json::<ApiError>().await.unwrap_or_else(|_| ApiError {
        code: "http".into(),
        message: format!("Beklenmeyen sunucu yanıtı: {status}"),
    }))
}

async fn send<T: DeserializeOwned>(builder: RequestBuilder) -> ApiResult<T> {
    send_raw(builder).await?.json().await.map_err(network_error)
}

async fn send_json<B: Serialize, T: DeserializeOwned>(method: Method, path: &str, body: &B) -> ApiResult<T> {
    send(request(method, path).json(body)).await
}

// ---- Kimlik doğrulama ----

pub async fn register(req: &RegisterRequest) -> ApiResult<Me> {
    send_json(Method::POST, "/auth/register", req).await
}

pub async fn login(req: &LoginRequest) -> ApiResult<Me> {
    send_json(Method::POST, "/auth/login", req).await
}

pub async fn logout() -> ApiResult<()> {
    send_raw(request(Method::POST, "/auth/logout")).await.map(|_| ())
}

/// Oturum açıksa kullanıcıyı, değilse `None` döndürür.
pub async fn me() -> ApiResult<Option<Me>> {
    match send(request(Method::GET, "/users/me")).await {
        Ok(me) => Ok(Some(me)),
        Err(e) if e.code == "unauthorized" => Ok(None),
        Err(e) => Err(e),
    }
}

// ---- Profil ve ayarlar ----

pub async fn update_profile(req: &UpdateProfile) -> ApiResult<Me> {
    send_json(Method::PATCH, "/users/me", req).await
}

pub async fn update_status(req: &UpdateStatus) -> ApiResult<Me> {
    send_json(Method::PUT, "/users/me/status", req).await
}

pub async fn update_settings(req: &UpdateSettings) -> ApiResult<Me> {
    send_json(Method::PATCH, "/users/me/settings", req).await
}

pub async fn upload_avatar(bytes: Vec<u8>, content_type: String) -> ApiResult<Me> {
    send(
        request(Method::PUT, "/users/me/avatar")
            .header("Content-Type", content_type)
            .body(bytes),
    )
    .await
}

pub async fn delete_avatar() -> ApiResult<Me> {
    send(request(Method::DELETE, "/users/me/avatar")).await
}

