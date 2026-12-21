//! Bildirim tercihleri: sunucu, kanal ya da sohbet bazında sessize alma.

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use shared::{NotifyLevel, NotifyOverride, ServerEvent, SetNotify};
use uuid::Uuid;

use super::{messages::check_thread_visible, place_for_user};
use crate::{AppState, auth::AuthUser, db::servers::ServerRow, error::AppResult};

/// `GET /api/notifications`
pub async fn list(State(state): State<AppState>, auth: AuthUser) -> AppResult<Json<Vec<NotifyOverride>>> {
    let rows: Vec<(Uuid, String)> = sqlx::query_as("SELECT target_id, level FROM notification_overrides WHERE user_id = $1")
        .bind(auth.user.id)
        .fetch_all(&state.db)
        .await?;
    Ok(Json(rows.into_iter().filter_map(|(target_id, l)| Some(NotifyOverride { target_id, level: NotifyLevel::parse(&l)? })).collect()))
}

/// `PUT /api/notifications/{id}`: `id` sunucu, kanal, sohbet ya da dizinin ilk mesajı olabilir.
pub async fn set(State(state): State<AppState>, auth: AuthUser, Path(id): Path<Uuid>, Json(req): Json<SetNotify>) -> AppResult<StatusCode> {
    let me = auth.user.id;
    if ServerRow::for_member(&state.db, id, me).await.is_err() && check_thread_visible(&state, id, me).await.is_err() {
        place_for_user(&state, id, me).await?;
    }
    match req.level {
        Some(level) => {
            sqlx::query(
                "INSERT INTO notification_overrides (user_id, target_id, level) VALUES ($1, $2, $3)
                 ON CONFLICT (user_id, target_id) DO UPDATE SET level = EXCLUDED.level",
            )
            .bind(me)
            .bind(id)
            .bind(level.as_str())
            .execute(&state.db)
            .await?;
        }
        None => {
            sqlx::query("DELETE FROM notification_overrides WHERE user_id = $1 AND target_id = $2").bind(me).bind(id).execute(&state.db).await?;
        }
    }
    state.hub.send_to_user(me, &ServerEvent::NotifyUpdated { target_id: id, level: req.level });
    Ok(StatusCode::NO_CONTENT)
}
