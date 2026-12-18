use axum::{Json, extract::State};
use shared::Health;

use crate::AppState;

/// Sunucunun ve veritabanı bağlantısının çalıştığını gösterir.
pub async fn health(State(state): State<AppState>) -> Json<Health> {
    let database = sqlx::query("SELECT 1").execute(&state.db).await.is_ok();
    Json(Health {
        status: "ok".into(),
        database,
        version: env!("CARGO_PKG_VERSION").into(),
    })
}
