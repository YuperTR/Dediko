//! Sunucular ve üyelik.

use shared::t;
use shared::ts;
use axum::{
    Json,
    body::Bytes,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
};
use serde::Deserialize;
use shared::{AuditAction, DiscoverServer, SERVER_DESCRIPTION_MAX,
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
    let old = Access::require(&state.db, id, auth.user.id, Perm::ManageServer).await?.server;
    let name = req.name.as_deref().map(validate_server_name).transpose()?;
    let description = req.description.as_deref().map(str::trim);
    if description.is_some_and(|d| d.chars().count() > SERVER_DESCRIPTION_MAX) {
        return Err(AppError::bad_request(
            "invalid_description",
            t!("Tanıtım en fazla {SERVER_DESCRIPTION_MAX} karakter olabilir.", "The description can be at most {SERVER_DESCRIPTION_MAX} characters."),
        ));
    }
    let server: ServerRow = sqlx::query_as(
        "UPDATE servers SET name = COALESCE($2, name), is_public = COALESCE($3, is_public), description = COALESCE($4, description)
         WHERE id = $1 RETURNING *",
    )
    .bind(id)
    .bind(name)
    .bind(req.is_public)
    .bind(description)
    .fetch_one(&state.db)
    .await?;
    let changed: Vec<&str> = [
        (server.name != old.name, "name"),
        (server.is_public != old.is_public, "public"),
        (server.description != old.description, "description"),
    ]
    .into_iter()
    .filter_map(|(c, key)| c.then_some(key))
    .collect();
    if !changed.is_empty() {
        super::audit::log(&state, id, Some(auth.user.id), AuditAction::ServerUpdated, Some(&server.name), None, Some(&changed.join(","))).await;
    }
    state.hub.send_to_server(&state.db, id, &ServerEvent::ServerUpdated(server.summary())).await;
    Ok(Json(detail(&state, id, auth.user.id).await?))
}

/// `DELETE /api/servers/{id}`: sunucuyu ve içindeki her şeyi siler.
pub async fn delete(State(state): State<AppState>, auth: AuthUser, Path(id): Path<Uuid>) -> AppResult<StatusCode> {
    let server = ServerRow::for_owner(&state.db, id, auth.user.id).await?;
    remove(&state, server).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Sunucuyu siler ve üyelerine haber verir.
pub async fn remove(state: &AppState, server: ServerRow) -> AppResult<()> {
    let id = server.id;
    // Silinince üyeler de silinir; önce kime haber verileceğini al.
    let members = server_member_ids(&state.db, id).await?;
    sqlx::query("DELETE FROM servers WHERE id = $1").bind(id).execute(&state.db).await?;
    uploads::remove(state, server.icon_url.as_deref()).await;
    state.hub.send_to(&members, &ServerEvent::ServerRemoved { server_id: id });
    super::voice::server_deleted(state, id);
    tracing::info!(server = %server.name, "sunucu silindi");
    Ok(())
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
    super::audit::log(&state, id, Some(auth.user.id), AuditAction::ServerUpdated, Some(&server.name), None, Some("icon")).await;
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
    super::audit::log(&state, id, Some(auth.user.id), AuditAction::ServerUpdated, Some(&server.name), None, Some("icon")).await;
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
    super::voice::left_server(&state, id, auth.user.id).await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct DiscoverQuery {
    #[serde(default)]
    q: String,
}

#[derive(sqlx::FromRow)]
struct DiscoverRow {
    #[sqlx(flatten)]
    server: ServerRow,
    member_count: i64,
    joined: bool,
}

/// `GET /api/discover?q=`: herkese açık sunucular, kalabalık olan önce. Yasaklandığın sunucular görünmez.
pub async fn discover(State(state): State<AppState>, auth: AuthUser, Query(query): Query<DiscoverQuery>) -> AppResult<Json<Vec<DiscoverServer>>> {
    // LIKE'ın özel karakterleri aranan metinde düz karakter sayılsın.
    let q = query.q.trim().replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
    let rows: Vec<DiscoverRow> = sqlx::query_as(
        "SELECT s.*, (SELECT count(*) FROM server_members m WHERE m.server_id = s.id) AS member_count,
                EXISTS (SELECT 1 FROM server_members m WHERE m.server_id = s.id AND m.user_id = $1) AS joined
         FROM servers s
         WHERE s.is_public AND (s.name ILIKE '%' || $2 || '%' OR s.description ILIKE '%' || $2 || '%')
           AND NOT EXISTS (SELECT 1 FROM bans b WHERE b.server_id = s.id AND b.user_id = $1)
         ORDER BY member_count DESC, s.created_at
         LIMIT 60",
    )
    .bind(auth.user.id)
    .bind(q)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(
        rows.into_iter()
            .map(|r| DiscoverServer {
                server: r.server.summary(),
                description: r.server.description,
                member_count: r.member_count,
                created_at: r.server.created_at,
                joined: r.joined,
            })
            .collect(),
    ))
}

/// `POST /api/servers/{id}/join`: herkese açık sunucuya davetsiz katılır. Zaten üyeyse bir şey yapmaz.
pub async fn join(State(state): State<AppState>, auth: AuthUser, Path(id): Path<Uuid>) -> AppResult<Json<ServerDetail>> {
    let public: Option<bool> =
        sqlx::query_scalar("SELECT is_public FROM servers WHERE id = $1").bind(id).fetch_optional(&state.db).await?;
    if public != Some(true) {
        return Err(AppError::not_found(ts!("Sunucu bulunamadı ya da herkese açık değil.", "Server not found or not public.")));
    }
    add_member(&state, id, auth.user.id).await?;
    Ok(Json(detail(&state, id, auth.user.id).await?))
}

/// Kişiyi sunucuya ekler ve haber verir; yasaklıysa reddeder. Zaten üyeyse `false` döner.
pub async fn add_member(state: &AppState, server_id: Uuid, user_id: Uuid) -> AppResult<bool> {
    let banned: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM bans WHERE server_id = $1 AND user_id = $2)")
        .bind(server_id)
        .bind(user_id)
        .fetch_one(&state.db)
        .await?;
    if banned {
        return Err(AppError::forbidden(ts!("Bu sunucudan yasaklandın; katılamazsın.", "You are banned from this server and can't join.")));
    }
    let joined = sqlx::query("INSERT INTO server_members (server_id, user_id) VALUES ($1, $2) ON CONFLICT DO NOTHING")
        .bind(server_id)
        .bind(user_id)
        .execute(&state.db)
        .await?
        .rows_affected()
        == 1;
    if joined {
        announce_join(state, server_id, user_id).await?;
    }
    Ok(joined)
}

/// Yeni üyeyi kendisine ve sunucudakilere bildirir.
pub async fn announce_join(state: &AppState, server_id: Uuid, user_id: Uuid) -> AppResult<()> {
    let server = ServerRow::for_member(&state.db, server_id, user_id).await?;
    tracing::info!(server = %server.name, %user_id, "sunucuya katıldı");
    state.hub.send_to_user(user_id, &ServerEvent::ServerAdded(server.summary()));
    let member = servers::member(&state.db, &state.hub, &server, user_id).await?;
    state.hub.send_to_server(&state.db, server.id, &ServerEvent::MemberJoined { server_id: server.id, member }).await;
    Ok(())
}
