mod auth;
mod health;
mod users;

use axum::{
    Router,
    extract::DefaultBodyLimit,
    routing::{get, post, put},
};
use shared::AVATAR_MAX_BYTES;
use tower_http::services::ServeDir;

use crate::AppState;

pub fn router(state: AppState) -> Router {
    let api = Router::new()
        .route("/health", get(health::health))
        .route("/auth/register", post(auth::register))
        .route("/auth/login", post(auth::login))
        .route("/auth/logout", post(auth::logout))
        .route("/users/me", get(users::me).patch(users::update_profile))
        .route("/users/me/status", put(users::update_status))
        .route("/users/me/settings", axum::routing::patch(users::update_settings))
        .route(
            "/users/me/avatar",
            put(users::upload_avatar)
                .delete(users::delete_avatar)
                // Varsayılan gövde sınırı 2 MB; avatar için biraz daha fazla.
                .layer(DefaultBodyLimit::max(AVATAR_MAX_BYTES + 1024)),
        )
        .route("/users/{id}", get(users::get_user));

    Router::new()
        .nest("/api", api)
        .nest_service("/uploads", ServeDir::new(&state.config.upload_dir))
        .with_state(state)
}
