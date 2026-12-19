//! Sunucular ve üyelik.

use shared::t;
use shared::ts;
use axum::{
    Json,
    body::Bytes,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
};
use shared::{
    CreateServer, Member, Perm, Permissions, SERVER_NAME_MAX, SERVER_NAME_MIN, ServerDetail, ServerEvent, ServerSummary,
    UpdateServer,
};
use uuid::Uuid;

use crate::{
    AppState,
    auth::AuthUser,
    db::{
        access::Access,
        servers::{self, ServerRow},
    },
    error::{AppError, AppResult},
    hub::server_member_ids,
    uploads,
};

fn validate_server_name(name: &str) -> AppResult<String> {
    let name = name.trim().to_owned();
    let len = name.chars().count();
    if !(SERVER_NAME_MIN..=SERVER_NAME_MAX).contains(&len) {
        return Err(AppError::bad_request(
            "invalid_name",
            t!("Sunucu adı {SERVER_NAME_MIN}-{SERVER_NAME_MAX} karakter olmalı.", "Server name must be {SERVER_NAME_MIN}-{SERVER_NAME_MAX} characters."),
        ));
    }
    Ok(name)
}

/// `GET /api/servers`: üye olduğum sunucular (katılma sırasına göre).
pub async fn list(State(state): State<AppState>, auth: AuthUser) -> AppResult<Json<Vec<ServerSummary>>> {
    let rows: Vec<ServerRow> = sqlx::query_as(
        "SELECT s.* FROM servers s
         JOIN server_members m ON m.server_id = s.id
         WHERE m.user_id = $1 ORDER BY m.joined_at",
    )
    .bind(auth.user.id)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(rows.iter().map(ServerRow::summary).collect()))
}

/// `POST /api/servers`: yeni sunucu. Varsayılan kategori ve #genel kanalı ile gelir.
pub async fn create(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(req): Json<CreateServer>,
) -> AppResult<(StatusCode, Json<ServerDetail>)> {
    let name = validate_server_name(&req.name)?;

    let mut tx = state.db.begin().await?;
    let server: ServerRow = sqlx::query_as("INSERT INTO servers (name, owner_id) VALUES ($1, $2) RETURNING *")
        .bind(&name)
        .bind(auth.user.id)
        .fetch_one(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO server_members (server_id, user_id) VALUES ($1, $2)")
        .bind(server.id)
        .bind(auth.user.id)
        .execute(&mut *tx)
        .await?;
    // Varsayılan rol: id'si sunucununkiyle aynı, herkeste var.
    sqlx::query("INSERT INTO roles (id, server_id, name, permissions) VALUES ($1, $1, 'herkes', $2)")
        .bind(server.id)
        .bind(Permissions::default_role().0)
        .execute(&mut *tx)
        .await?;
    let category_id: Uuid =
        sqlx::query_scalar("INSERT INTO categories (server_id, name) VALUES ($1, 'Metin kanalları') RETURNING id")
            .bind(server.id)
            .fetch_one(&mut *tx)
            .await?;
    sqlx::query("INSERT INTO channels (server_id, category_id, name) VALUES ($1, $2, 'genel')")
        .bind(server.id)
        .bind(category_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    tracing::info!(server = %server.name, owner = %auth.user.username, "sunucu oluşturuldu");
    state.hub.send_to_user(auth.user.id, &ServerEvent::ServerAdded(server.summary()));
    Ok((StatusCode::CREATED, Json(detail(&state, server.id, auth.user.id).await?)))
}

/// Sunucunun bu kullanıcıya görünen hali.
pub async fn detail(state: &AppState, server_id: Uuid, user_id: Uuid) -> AppResult<ServerDetail> {
    Access::load(&state.db, server_id, user_id).await?.detail(&state.db).await
}

/// `GET /api/servers/{id}`
pub async fn get(State(state): State<AppState>, auth: AuthUser, Path(id): Path<Uuid>) -> AppResult<Json<ServerDetail>> {
    Ok(Json(detail(&state, id, auth.user.id).await?))
}

/// `PATCH /api/servers/{id}`
pub async fn update(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateServer>,
) -> AppResult<Json<ServerDetail>> {
    Access::require(&state.db, id, auth.user.id, Perm::ManageServer).await?;
    let name = req.name.as_deref().map(validate_server_name).transpose()?;
    let server: ServerRow = sqlx::query_as(
        "UPDATE servers SET name = COALESCE($2, name), is_public = COALESCE($3, is_public)
         WHERE id = $1 RETURNING *",
    )
    .bind(id)
    .bind(name)
    .bind(req.is_public)
    .fetch_one(&state.db)
    .await?;
    state.hub.send_to_server(&state.db, id, &ServerEvent::ServerUpdated(server.summary())).await;
    Ok(Json(detail(&state, id, auth.user.id).await?))
}

/// `DELETE /api/servers/{id}`: sunucuyu ve içindeki her şeyi siler.
pub async fn delete(State(state): State<AppState>, auth: AuthUser, Path(id): Path<Uuid>) -> AppResult<StatusCode> {
    let server = ServerRow::for_owner(&state.db, id, auth.user.id).await?;
    // Silinince üyeler de silinir; önce kime haber verileceğini al.
    let members = server_member_ids(&state.db, id).await?;
    sqlx::query("DELETE FROM servers WHERE id = $1").bind(id).execute(&state.db).await?;
    uploads::remove(&state, server.icon_url.as_deref()).await;
    state.hub.send_to(&members, &ServerEvent::ServerRemoved { server_id: id });
    tracing::info!(server = %server.name, "sunucu silindi");
    Ok(StatusCode::NO_CONTENT)
}

/// `PUT /api/servers/{id}/icon`
pub async fn upload_icon(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    body: Bytes,
) -> AppResult<Json<ServerDetail>> {
    let old = Access::require(&state.db, id, auth.user.id, Perm::ManageServer).await?.server;
    let url = uploads::save_image(&state, "icons", &headers, &body).await?;
    let server: ServerRow = sqlx::query_as("UPDATE servers SET icon_url = $2 WHERE id = $1 RETURNING *")
        .bind(id)
        .bind(url)
        .fetch_one(&state.db)
        .await?;
    uploads::remove(&state, old.icon_url.as_deref()).await;
    state.hub.send_to_server(&state.db, id, &ServerEvent::ServerUpdated(server.summary())).await;
    Ok(Json(detail(&state, id, auth.user.id).await?))
}

/// `DELETE /api/servers/{id}/icon`
pub async fn delete_icon(State(state): State<AppState>, auth: AuthUser, Path(id): Path<Uuid>) -> AppResult<Json<ServerDetail>> {
    let old = Access::require(&state.db, id, auth.user.id, Perm::ManageServer).await?.server;
    let server: ServerRow = sqlx::query_as("UPDATE servers SET icon_url = NULL WHERE id = $1 RETURNING *")
        .bind(id)
        .fetch_one(&state.db)
        .await?;
    uploads::remove(&state, old.icon_url.as_deref()).await;
    state.hub.send_to_server(&state.db, id, &ServerEvent::ServerUpdated(server.summary())).await;
    Ok(Json(detail(&state, id, auth.user.id).await?))
}

/// `GET /api/servers/{id}/members`
pub async fn members(State(state): State<AppState>, auth: AuthUser, Path(id): Path<Uuid>) -> AppResult<Json<Vec<Member>>> {
    let server = ServerRow::for_member(&state.db, id, auth.user.id).await?;
    Ok(Json(servers::members(&state.db, &state.hub, &server).await?))
}

/// `POST /api/servers/{id}/leave`
pub async fn leave(State(state): State<AppState>, auth: AuthUser, Path(id): Path<Uuid>) -> AppResult<StatusCode> {
    let server = ServerRow::for_member(&state.db, id, auth.user.id).await?;
    if server.owner_id == auth.user.id {
        return Err(AppError::bad_request(
            "owner_cannot_leave",
            ts!("Sunucu sahibi sunucudan ayrılamaz. Sunucuyu silebilirsin.", "The owner can't leave the server. You can delete it instead."),
        ));
    }
    sqlx::query("DELETE FROM server_members WHERE server_id = $1 AND user_id = $2")
        .bind(id)
        .bind(auth.user.id)
        .execute(&state.db)
        .await?;
    state.hub.send_to_user(auth.user.id, &ServerEvent::ServerRemoved { server_id: id });
    state
        .hub
        .send_to_server(&state.db, id, &ServerEvent::MemberLeft { server_id: id, user_id: auth.user.id })
        .await;
    Ok(StatusCode::NO_CONTENT)
}
