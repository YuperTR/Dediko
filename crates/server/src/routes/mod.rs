mod health;

use axum::{Router, routing::get};

use crate::AppState;

pub fn router(state: AppState) -> Router {
    let api = Router::new().route("/health", get(health::health));

    Router::new().nest("/api", api).with_state(state)
}
