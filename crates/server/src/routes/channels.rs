//! Kategoriler ve kanallar.

use shared::ts;
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use shared::{AuditAction, 
    CATEGORY_NAME_MAX, CHANNEL_NAME_MAX, CHANNEL_TOPIC_MAX, Category, Channel, ChannelKind,
    CreateCategory, CreateChannel, Override, Perm, Permissions, ServerEvent, UpdateCategory, UpdateChannel, normalize_channel_name,
};
use uuid::Uuid;

use crate::{
    AppState,
    auth::AuthUser,
    db::{
        access::{self, Access, clean_overrides},
        servers::{self, CategoryRow, Ordered, next_position},
    },
    error::{AppError, AppResult, check_len},
};

fn validate_category_name(name: &str) -> AppResult<String> {
    let name = name.trim().to_owned();
    if name.is_empty() {
        return Err(AppError::bad_request("invalid_name", ts!("Kategori adı boş olamaz.", "Category name can't be empty.")));
    }
    check_len(&name, CATEGORY_NAME_MAX, ts!("Kategori adı", "Category name"))?;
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
        return Err(AppError::bad_request("invalid_name", ts!("Kanal adı en az bir harf ya da rakam içermeli.", "Channel name must contain a letter or digit.")));
    }
    check_len(&name, CHANNEL_NAME_MAX, ts!("Kanal adı", "Channel name"))?;
    Ok(name)
}

fn clean_topic(topic: Option<String>) -> AppResult<Option<String>> {
    let topic = topic.map(|t| t.trim().to_owned()).filter(|t| !t.is_empty());
    if let Some(t) = &topic {
        check_len(t, CHANNEL_TOPIC_MAX, ts!("Kanal konusu", "Channel topic"))?;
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
        return Err(AppError::bad_request("invalid_category", ts!("Kategori bu sunucuda bulunamadı.", "Category not found on this server.")));
    }
    Ok(())
}

async fn category_to_manage(state: &AppState, id: Uuid, user_id: Uuid) -> AppResult<CategoryRow> {
    let category: CategoryRow = sqlx::query_as("SELECT * FROM categories WHERE id = $1")
        .bind(id)
        .fetch_optional(&state.db)
        .await?
        .ok_or_else(|| AppError::not_found(ts!("Kategori bulunamadı.", "Category not found.")))?;
    Access::require(&state.db, category.server_id, user_id, Perm::ManageChannels).await?;
    Ok(category)
}

/// Kanal ve isteği yapanın yetkileri. Göremediği kanalı yönetemez.
async fn channel_to_manage(state: &AppState, id: Uuid, user_id: Uuid) -> AppResult<(Channel, Access)> {
    let not_found = || AppError::not_found(ts!("Kanal bulunamadı.", "Channel not found."));
    let channel = servers::channel(&state.db, id).await?.ok_or_else(not_found)?;
    let access = Access::require(&state.db, channel.server_id, user_id, Perm::ManageChannels).await?;
    if !access.in_channel(&channel).has(Perm::ViewChannels) {
        return Err(not_found());
    }
    Ok((channel, access))
}

/// Yöneten kişi, yaptığı değişiklikle kanalı kendisinden gizleyemez.
fn check_still_visible(access: &Access, channel: &Channel) -> AppResult<()> {
    if !access.in_channel(channel).has(Perm::ViewChannels) {
        return Err(AppError::bad_request("would_hide", ts!("Bu izinlerle kanalı sen de göremezsin. Kendi rollerinden birini ekle.", "With these permissions you couldn't see the channel either. Add one of your own roles.")));
    }
    Ok(())
}

async fn save_overrides(tx: &mut sqlx::PgConnection, channel_id: Uuid, list: &[Override]) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM channel_overrides WHERE channel_id = $1").bind(channel_id).execute(&mut *tx).await?;
    for o in list {
        sqlx::query("INSERT INTO channel_overrides (channel_id, role_id, allow, deny) VALUES ($1, $2, $3, $4)")
            .bind(channel_id)
            .bind(o.role_id)
            .bind(o.allow.0)
            .bind(o.deny.0)
            .execute(&mut *tx)
            .await?;
    }
    Ok(())
}

/// Özel kanal @herkes'e açılamaz; "özel" demenin anlamı kalmazdı.
fn close_to_everyone(server_id: Uuid, is_private: bool, list: &mut Vec<Override>) {
    if is_private {
        for o in list.iter_mut().filter(|o| o.role_id == server_id) {
            o.allow = o.allow.with(Perm::ViewChannels, false);
        }
        list.retain(|o| (o.allow | o.deny) != Permissions::NONE);
    }
}

/// Kanalı görebilenlere gönderir.
async fn send_to_viewers(state: &AppState, access: &Access, channel: &Channel, event: &ServerEvent) -> AppResult<()> {
    let ids = access::viewers(&state.db, &access.server, channel).await?;
    state.hub.send_to(&ids, event);
    Ok(())
}

// ---- Kategoriler ----

/// `POST /api/servers/{id}/categories`
pub async fn create_category(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(server_id): Path<Uuid>,
    Json(req): Json<CreateCategory>,
) -> AppResult<(StatusCode, Json<Category>)> {
    Access::require(&state.db, server_id, auth.user.id, Perm::ManageChannels).await?;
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
    super::audit::log(&state, server_id, Some(auth.user.id), AuditAction::CategoryCreated, Some(&category.name), None, None).await;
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
    let old = category_to_manage(&state, id, auth.user.id).await?;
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
    // Sürükleyip sıralamak kayda geçmez.
    if category.name != old.name {
        super::audit::log(&state, category.server_id, Some(auth.user.id), AuditAction::CategoryUpdated, Some(&category.name), None, Some(&old.name)).await;
    }
    state.hub.send_to_server(&state.db, category.server_id, &ServerEvent::CategoryUpdated(category.clone())).await;
    Ok(Json(category))
}

/// `DELETE /api/categories/{id}`: içindeki kanallar silinmez, kategorisiz kalır.
pub async fn delete_category(State(state): State<AppState>, auth: AuthUser, Path(id): Path<Uuid>) -> AppResult<StatusCode> {
    let category = category_to_manage(&state, id, auth.user.id).await?;
    sqlx::query("DELETE FROM categories WHERE id = $1").bind(id).execute(&state.db).await?;
    super::audit::log(&state, category.server_id, Some(auth.user.id), AuditAction::CategoryDeleted, Some(&category.name), None, None).await;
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
    let access = Access::require(&state.db, server_id, auth.user.id, Perm::ManageChannels).await?;
    let name = validate_channel_name(&req.name, req.kind)?;
    let topic = clean_topic(req.topic)?;
    if let Some(category_id) = req.category_id {
        ensure_category_in(&state, category_id, server_id).await?;
    }
    let mut overrides = clean_overrides(&access, access.permissions(), &[], req.overrides)?;
    close_to_everyone(server_id, req.is_private, &mut overrides);
    let channel = Channel {
        id: Uuid::new_v4(),
        server_id,
        category_id: req.category_id,
        name,
        kind: req.kind,
        topic,
        is_private: req.is_private,
        position: next_position(&state.db, Ordered::Channels, server_id).await?,
        overrides,
    };
    check_still_visible(&access, &channel)?;

    let mut tx = state.db.begin().await?;
    sqlx::query(
        "INSERT INTO channels (id, server_id, category_id, name, kind, topic, is_private, position)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(channel.id)
    .bind(server_id)
    .bind(channel.category_id)
    .bind(&channel.name)
    .bind(channel.kind.as_str())
    .bind(&channel.topic)
    .bind(channel.is_private)
    .bind(channel.position)
    .execute(&mut *tx)
    .await?;
    save_overrides(&mut tx, channel.id, &channel.overrides).await?;
    tx.commit().await?;
    super::audit::log(&state, server_id, Some(auth.user.id), AuditAction::ChannelCreated, Some(&format!("#{}", channel.name)), None, None).await;
    send_to_viewers(&state, &access, &channel, &ServerEvent::ChannelCreated(channel.clone())).await?;
    Ok((StatusCode::CREATED, Json(channel)))
}

/// `PATCH /api/channels/{id}`
pub async fn update_channel(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateChannel>,
) -> AppResult<Json<Channel>> {
    let (old, access) = channel_to_manage(&state, id, auth.user.id).await?;
    let mut new = old.clone();
    if let Some(name) = &req.name {
        new.name = validate_channel_name(name, old.kind)?;
    }
    if let Some(topic) = req.topic {
        new.topic = clean_topic(Some(topic))?;
    }
    if let Some(category_id) = req.category_id {
        if let Some(category_id) = category_id {
            ensure_category_in(&state, category_id, old.server_id).await?;
        }
        new.category_id = category_id;
    }
    new.is_private = req.is_private.unwrap_or(old.is_private);
    new.position = req.position.unwrap_or(old.position);
    if let Some(list) = req.overrides {
        new.overrides = clean_overrides(&access, access.in_channel(&old), &old.overrides, list)?;
    }
    close_to_everyone(old.server_id, new.is_private, &mut new.overrides);
    check_still_visible(&access, &new)?;

    let mut tx = state.db.begin().await?;
    sqlx::query("UPDATE channels SET name = $2, topic = $3, category_id = $4, is_private = $5, position = $6 WHERE id = $1")
        .bind(id)
        .bind(&new.name)
        .bind(&new.topic)
        .bind(new.category_id)
        .bind(new.is_private)
        .bind(new.position)
        .execute(&mut *tx)
        .await?;
    if new.overrides != old.overrides {
        save_overrides(&mut tx, id, &new.overrides).await?;
    }
    tx.commit().await?;
    let changed: Vec<&str> = [
        (new.name != old.name, "name"),
        (new.topic != old.topic, "topic"),
        (new.category_id != old.category_id, "category"),
        (new.is_private != old.is_private, "private"),
        (new.overrides != old.overrides, "permissions"),
    ]
    .into_iter()
    .filter_map(|(c, k)| c.then_some(k))
    .collect();
    if !changed.is_empty() {
        let target = format!("#{}", new.name);
        super::audit::log(&state, old.server_id, Some(auth.user.id), AuditAction::ChannelUpdated, Some(&target), None, Some(&changed.join(","))).await;
    }
    if new.is_private != old.is_private || new.overrides != old.overrides {
        // Kanalı görenler değişmiş olabilir.
        super::roles::sync_channels(&state, &access.server, None).await?;
    } else {
        send_to_viewers(&state, &access, &new, &ServerEvent::ChannelUpdated(new.clone())).await?;
    }
    Ok(Json(new))
}

/// `DELETE /api/channels/{id}`
pub async fn delete_channel(State(state): State<AppState>, auth: AuthUser, Path(id): Path<Uuid>) -> AppResult<StatusCode> {
    let (channel, access) = channel_to_manage(&state, id, auth.user.id).await?;
    sqlx::query("DELETE FROM channels WHERE id = $1").bind(id).execute(&state.db).await?;
    super::audit::log(&state, channel.server_id, Some(auth.user.id), AuditAction::ChannelDeleted, Some(&format!("#{}", channel.name)), None, None).await;
    super::voice::room_deleted(&state, id);
    let event = ServerEvent::ChannelDeleted { server_id: channel.server_id, channel_id: id };
    send_to_viewers(&state, &access, &channel, &event).await?;
    Ok(StatusCode::NO_CONTENT)
}
