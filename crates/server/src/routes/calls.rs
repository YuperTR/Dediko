//! Birebir aramalarda iki tarafın sinyallerini birbirine iletir.

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use shared::{CallMessage, ServerEvent, ts};
use uuid::Uuid;

use super::{
    messages::{Place, check_not_blocked},
    place_for_user,
};
use crate::{
    AppState,
    auth::AuthUser,
    error::{AppError, AppResult},
};

/// `POST /api/calls/{id}`: `id` birebir sohbet. Sinyal karşı tarafa ve
/// gönderenin diğer sekmelerine gider (orada çalan telefon sussun diye).
pub async fn signal(State(state): State<AppState>, auth: AuthUser, Path(id): Path<Uuid>, Json(message): Json<CallMessage>) -> AppResult<StatusCode> {
    let place = place_for_user(&state, id, auth.user.id).await?;
    if !matches!(place, Place::Conversation(_, _, false)) {
        return Err(AppError::bad_request("not_direct", ts!("Sadece birebir sohbetlerde arama yapılabilir.", "Calls only work in one-to-one chats.")));
    }
    if message.signal.is_too_big() {
        return Err(AppError::bad_request("signal_too_big", ts!("Arama bilgisi çok büyük.", "The call data is too large.")));
    }
    if message.signal.needs_permission() {
        check_not_blocked(&state, &place).await?;
    }
    place.broadcast(&state, &ServerEvent::Call { conversation_id: id, from: auth.user.id, message }).await;
    Ok(StatusCode::NO_CONTENT)
}
