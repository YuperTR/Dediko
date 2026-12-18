//! Kategoriler ve kanallar.

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use shared::{
    CATEGORY_NAME_MAX, CHANNEL_NAME_MAX, CHANNEL_TOPIC_MAX, Category, Channel, ChannelKind,
    CreateCategory, CreateChannel, ServerEvent, UpdateCategory, UpdateChannel, normalize_channel_name,
};
use uuid::Uuid;

use crate::{
    AppState,
    auth::AuthUser,
    db::servers::{CategoryRow, ChannelRow, Ordered, ServerRow, next_position},
    error::{AppError, AppResult, check_len},
};

fn validate_category_name(name: &str) -> AppResult<String> {
    let name = name.trim().to_owned();
    if name.is_empty() {
        return Err(AppError::bad_request("invalid_name", "Kategori adı boş olamaz."));
    }
    check_len(&name, CATEGORY_NAME_MAX, "Kategori adı")?;
    Ok(name)
}

/// Metin ve duyuru kanallarının adı "genel-sohbet" biçimine getirilir;
/// sesli kanallar olduğu gibi kalır ("Oyun Odası").
fn validate_channel_name(name: &str, kind: ChannelKind) -> AppResult<String> {
    let name = match kind {
        ChannelKind::Voice => name.trim().to_owned(),
        _ => normalize_channel_name(name),
    };
    if name.is_empty() {
        return Err(AppError::bad_request("invalid_name", "Kanal adı en az bir harf ya da rakam içermeli."));
    }
    check_len(&name, CHANNEL_NAME_MAX, "Kanal adı")?;
    Ok(name)
}

fn clean_topic(topic: Option<String>) -> AppResult<Option<String>> {
    let topic = topic.map(|t| t.trim().to_owned()).filter(|t| !t.is_empty());
    if let Some(t) = &topic {
        check_len(t, CHANNEL_TOPIC_MAX, "Kanal konusu")?;
    }
    Ok(topic)
}

/// Kategorinin bu sunucuya ait olduğunu doğrular.
async fn ensure_category_in(state: &AppState, category_id: Uuid, server_id: Uuid) -> AppResult<()> {
    let ok: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM categories WHERE id = $1 AND server_id = $2)")
        .bind(category_id)
        .bind(server_id)
        .fetch_one(&state.db)
        .await?;
    if !ok {
        return Err(AppError::bad_request("invalid_category", "Kategori bu sunucuda bulunamadı."));
    }
    Ok(())
}

async fn category_for_owner(state: &AppState, id: Uuid, user_id: Uuid) -> AppResult<CategoryRow> {
    let category: CategoryRow = sqlx::query_as("SELECT * FROM categories WHERE id = $1")
        .bind(id)
        .fetch_optional(&state.db)
        .await?
        .ok_or_else(|| AppError::not_found("Kategori bulunamadı."))?;
    ServerRow::for_owner(&state.db, category.server_id, user_id).await?;
    Ok(category)
}

async fn channel_for_owner(state: &AppState, id: Uuid, user_id: Uuid) -> AppResult<ChannelRow> {
    let channel: ChannelRow = sqlx::query_as("SELECT * FROM channels WHERE id = $1")
        .bind(id)
        .fetch_optional(&state.db)
        .await?
        .ok_or_else(|| AppError::not_found("Kanal bulunamadı."))?;
    ServerRow::for_owner(&state.db, channel.server_id, user_id).await?;
    Ok(channel)
}

// ---- Kategoriler ----

/// `POST /api/servers/{id}/categories`
pub async fn create_category(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(server_id): Path<Uuid>,
    Json(req): Json<CreateCategory>,
) -> AppResult<(StatusCode, Json<Category>)> {
    ServerRow::for_owner(&state.db, server_id, auth.user.id).await?;
    let name = validate_category_name(&req.name)?;
    let position = next_position(&state.db, Ordered::Categories, server_id).await?;
    let row: CategoryRow =
        sqlx::query_as("INSERT INTO categories (server_id, name, position) VALUES ($1, $2, $3) RETURNING *")
            .bind(server_id)
            .bind(name)
            .bind(position)
            .fetch_one(&state.db)
            .await?;
    let category = row.into_api();
    state.hub.send_to_server(&state.db, server_id, &ServerEvent::CategoryCreated(category.clone())).await;
    Ok((StatusCode::CREATED, Json(category)))
}

/// `PATCH /api/categories/{id}`
pub async fn update_category(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateCategory>,
) -> AppResult<Json<Category>> {
    category_for_owner(&state, id, auth.user.id).await?;
    let name = req.name.as_deref().map(validate_category_name).transpose()?;
    let row: CategoryRow = sqlx::query_as(
        "UPDATE categories SET name = COALESCE($2, name), position = COALESCE($3, position)
         WHERE id = $1 RETURNING *",
    )
    .bind(id)
    .bind(name)
    .bind(req.position)
    .fetch_one(&state.db)
    .await?;
    let category = row.into_api();
    state.hub.send_to_server(&state.db, category.server_id, &ServerEvent::CategoryUpdated(category.clone())).await;
    Ok(Json(category))
}

/// `DELETE /api/categories/{id}`: içindeki kanallar silinmez, kategorisiz kalır.
pub async fn delete_category(State(state): State<AppState>, auth: AuthUser, Path(id): Path<Uuid>) -> AppResult<StatusCode> {
    let category = category_for_owner(&state, id, auth.user.id).await?;
    sqlx::query("DELETE FROM categories WHERE id = $1").bind(id).execute(&state.db).await?;
    // İstemci, bu kategorideki kanalları kendisi kategorisiz yapar (veritabanındaki ON DELETE SET NULL gibi).
    let event = ServerEvent::CategoryDeleted { server_id: category.server_id, category_id: id };
    state.hub.send_to_server(&state.db, category.server_id, &event).await;
    Ok(StatusCode::NO_CONTENT)
}

// ---- Kanallar ----

/// `POST /api/servers/{id}/channels`
pub async fn create_channel(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(server_id): Path<Uuid>,
    Json(req): Json<CreateChannel>,
) -> AppResult<(StatusCode, Json<Channel>)> {
    ServerRow::for_owner(&state.db, server_id, auth.user.id).await?;
    let name = validate_channel_name(&req.name, req.kind)?;
    let topic = clean_topic(req.topic)?;
    if let Some(category_id) = req.category_id {
        ensure_category_in(&state, category_id, server_id).await?;
    }
    let position = next_position(&state.db, Ordered::Channels, server_id).await?;
    let row: ChannelRow = sqlx::query_as(
        "INSERT INTO channels (server_id, category_id, name, kind, topic, is_private, position)
         VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING *",
    )
    .bind(server_id)
    .bind(req.category_id)
    .bind(name)
    .bind(req.kind.as_str())
    .bind(topic)
    .bind(req.is_private)
    .bind(position)
    .fetch_one(&state.db)
    .await?;
    let channel = row.into_api();
    state.hub.send_to_server(&state.db, server_id, &ServerEvent::ChannelCreated(channel.clone())).await;
    Ok((StatusCode::CREATED, Json(channel)))
}

/// `PATCH /api/channels/{id}`
pub async fn update_channel(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateChannel>,
) -> AppResult<Json<Channel>> {
    let channel = channel_for_owner(&state, id, auth.user.id).await?;
    let kind = ChannelKind::parse(&channel.kind).unwrap_or(ChannelKind::Text);
    let name = req.name.as_deref().map(|n| validate_channel_name(n, kind)).transpose()?;
    if let Some(Some(category_id)) = req.category_id {
        ensure_category_in(&state, category_id, channel.server_id).await?;
    }
    let topic = req.topic.map(|t| clean_topic(Some(t))).transpose()?;

    let row: ChannelRow = sqlx::query_as(
        "UPDATE channels SET
            name        = COALESCE($2, name),
            topic       = CASE WHEN $3 THEN $4 ELSE topic END,
            category_id = CASE WHEN $5 THEN $6 ELSE category_id END,
            is_private  = COALESCE($7, is_private),
            position    = COALESCE($8, position)
         WHERE id = $1 RETURNING *",
    )
    .bind(id)
    .bind(name)
    .bind(topic.is_some())
    .bind(topic.flatten())
    .bind(req.category_id.is_some())
    .bind(req.category_id.flatten())
    .bind(req.is_private)
    .bind(req.position)
    .fetch_one(&state.db)
    .await?;
    let channel = row.into_api();
    state.hub.send_to_server(&state.db, channel.server_id, &ServerEvent::ChannelUpdated(channel.clone())).await;
    Ok(Json(channel))
}

/// `DELETE /api/channels/{id}`
pub async fn delete_channel(State(state): State<AppState>, auth: AuthUser, Path(id): Path<Uuid>) -> AppResult<StatusCode> {
    let channel = channel_for_owner(&state, id, auth.user.id).await?;
    sqlx::query("DELETE FROM channels WHERE id = $1").bind(id).execute(&state.db).await?;
    let event = ServerEvent::ChannelDeleted { server_id: channel.server_id, channel_id: id };
    state.hub.send_to_server(&state.db, channel.server_id, &event).await;
    Ok(StatusCode::NO_CONTENT)
}
