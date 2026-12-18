//! Sunucuyla konuşan istemci. Tüm düzenler bunu kullanır.

use shared::Health;

/// Sunucunun adresi. Derleme sırasında `DEDIKO_API` ile değiştirilebilir.
pub const API_BASE: &str = match option_env!("DEDIKO_API") {
    Some(url) => url,
    None => "http://localhost:3000",
};

pub async fn health() -> Result<Health, String> {
    reqwest::get(format!("{API_BASE}/api/health"))
        .await
        .map_err(|e| e.to_string())?
        .json::<Health>()
        .await
        .map_err(|e| e.to_string())
}
