//! Roller: oluşturma, düzenleme, sıralama ve üyelere verme.

use shared::t;
use shared::ts;
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use shared::{AuditAction, 
    CreateRole, Member, Perm, Permissions, ROLE_NAME_MAX, ROLES_PER_SERVER, Role, RoleOrder, ServerEvent, UpdateRole, is_color,
    role_handle,
};
use uuid::Uuid;

use crate::{
    AppState,
    auth::AuthUser,
    db::{
        access::{self, Access, RoleRow},
        servers::{self, ServerRow},
    },
    error::{AppError, AppResult, check_len},
};

/// Rol ya da kanal izni değişince, çevrimiçi üyelere görebildikleri kanalları gönderir.
/// `only`: sadece bu üye etkilendiyse.
pub async fn sync_channels(state: &AppState, server: &ServerRow, only: Option<Uuid>) -> AppResult<()> {
    let roles = access::roles(&state.db, server.id).await?;
    let channels = servers::channels(&state.db, server.id).await?;
    for (user_id, standing) in access::standings(&state.db, server).await? {
        if only.is_some_and(|u| u != user_id) || !state.hub.is_online(user_id) {
            continue;
        }
        let access = Access { server: server.clone(), roles: roles.clone(), standing };
        let event = ServerEvent::ChannelsSynced { server_id: server.id, channels: access.visible(channels.clone()) };
        state.hub.send_to_user(user_id, &event);
    }
    Ok(())
}

/// Üyenin son halini herkese bildirir ve döndürür.
pub async fn broadcast_member(state: &AppState, server: &ServerRow, user_id: Uuid) -> AppResult<Member> {
    let member = servers::member(&state.db, &state.hub, server, user_id).await?;
    let event = ServerEvent::MemberUpdated { server_id: server.id, member: member.clone() };
    state.hub.send_to_server(&state.db, server.id, &event).await;
    Ok(member)
}

/// Rollerin son halini herkese bildirir, sonra kanal görünürlüğünü tazeler.
async fn broadcast_roles(state: &AppState, server: &ServerRow) -> AppResult<Vec<Role>> {
    let roles = access::roles(&state.db, server.id).await?;
    let event = ServerEvent::RolesUpdated { server_id: server.id, roles: roles.clone() };
    state.hub.send_to_server(&state.db, server.id, &event).await;
    sync_channels(state, server, None).await?;
    Ok(roles)
}

/// `except`: düzenlenen rolün kendisi.
fn validate_name(name: &str, roles: &[Role], except: Option<Uuid>) -> AppResult<String> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let handle = role_handle(&name);
    if handle.is_empty() {
        return Err(AppError::bad_request("invalid_name", ts!("Rol adı en az bir harf ya da rakam içermeli.", "Role name must contain a letter or digit.")));
    }
    check_len(&name, ROLE_NAME_MAX, ts!("Rol adı", "Role name"))?;
    // "@ad" hangi rolü andığını bilebilsin diye adlar tekrarlanamaz.
    if handle == "herkes" || roles.iter().any(|r| Some(r.id) != except && r.handle() == handle) {
        return Err(AppError::conflict("role_exists", ts!("Bu adda bir rol zaten var.", "A role with this name already exists.")));
    }
    Ok(name)
}

fn validate_color(color: Option<String>) -> AppResult<Option<String>> {
    match color {
        Some(c) if !is_color(&c) => Err(AppError::bad_request("invalid_color", ts!("Renk geçersiz.", "Invalid color."))),
        c => Ok(c.map(|c| c.to_ascii_lowercase())),
    }
}

/// Kimse kendisinde olmayan bir izni bir role ekleyemez ya da rolden çıkaramaz.
fn check_grant(access: &Access, old: Permissions, new: Permissions) -> AppResult<()> {
    if !Permissions::all().contains(new) {
        return Err(AppError::bad_request("invalid_permissions", ts!("Bilinmeyen izin.", "Unknown permission.")));
    }
    if !access.permissions().contains(old ^ new) {
        return Err(AppError::forbidden(ts!("Kendinde olmayan bir izni değiştiremezsin.", "You can't change a permission you don't have.")));
    }
    Ok(())
}

fn check_above(access: &Access, role: &Role) -> AppResult<()> {
    if !access.is_above(role) {
        return Err(AppError::forbidden(ts!("Kendi rolünle aynı sırada ya da üstünde olan bir rolü yönetemezsin.", "You can't manage a role at or above your own.")));
    }
    Ok(())
}

async fn access_for_role(state: &AppState, role_id: Uuid, user_id: Uuid) -> AppResult<(Access, Role)> {
    let not_found = || AppError::not_found(ts!("Rol bulunamadı.", "Role not found."));
    let server_id: Option<Uuid> =
        sqlx::query_scalar("SELECT server_id FROM roles WHERE id = $1").bind(role_id).fetch_optional(&state.db).await?;
    let access = Access::load(&state.db, server_id.ok_or_else(not_found)?, user_id).await.map_err(|_| not_found())?;
    if !access.can(Perm::ManageRoles) {
        return Err(AppError::forbidden(ts!("Bu işlem için yetkin yok.", "You don't have permission to do that.")));
    }
    let role = access.role(role_id)?.clone();
    Ok((access, role))
}

/// `POST /api/servers/{id}/roles`: yeni rol en alta (@herkes'in hemen üstüne) eklenir.
pub async fn create(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(server_id): Path<Uuid>,
    Json(req): Json<CreateRole>,
) -> AppResult<(StatusCode, Json<Role>)> {
    let access = Access::require(&state.db, server_id, auth.user.id, Perm::ManageRoles).await?;
    if access.roles.len() >= ROLES_PER_SERVER {
        return Err(AppError::bad_request("too_many_roles", t!("Bir sunucuda en fazla {ROLES_PER_SERVER} rol olabilir.", "A server can have at most {ROLES_PER_SERVER} roles.")));
    }
    let name = validate_name(&req.name, &access.roles, None)?;
    let color = validate_color(req.color)?;
    check_grant(&access, Permissions::NONE, req.permissions)?;

    let mut tx = state.db.begin().await?;
    sqlx::query("UPDATE roles SET position = position + 1 WHERE server_id = $1 AND id <> server_id")
        .bind(server_id)
        .execute(&mut *tx)
        .await?;
    let row: RoleRow = sqlx::query_as(
        "INSERT INTO roles (server_id, name, color, permissions, position) VALUES ($1, $2, $3, $4, 1) RETURNING *",
    )
    .bind(server_id)
    .bind(name)
    .bind(color)
    .bind(req.permissions.0)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    let role = row.into_api();
    super::audit::log(&state, server_id, Some(auth.user.id), AuditAction::RoleCreated, Some(&role.name), None, None).await;
    broadcast_roles(&state, &access.server).await?;
    Ok((StatusCode::CREATED, Json(role)))
}

/// `PATCH /api/roles/{id}`: varsayılan rolün sadece izinleri değişir.
pub async fn update(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateRole>,
) -> AppResult<Json<Role>> {
    let (access, role) = access_for_role(&state, id, auth.user.id).await?;
    check_above(&access, &role)?;
    if role.is_default() && (req.name.is_some() || req.color.is_some()) {
        return Err(AppError::bad_request("default_role", ts!("@herkes rolünün adı ve rengi değiştirilemez.", "The @herkes role can't be renamed or recolored.")));
    }
    let name = req.name.as_deref().map(|n| validate_name(n, &access.roles, Some(id))).transpose()?;
    let color = req.color.map(validate_color).transpose()?;
    if let Some(p) = req.permissions {
        check_grant(&access, role.permissions, p)?;
    }
    let row: RoleRow = sqlx::query_as(
        "UPDATE roles SET name = COALESCE($2, name), color = CASE WHEN $3 THEN $4 ELSE color END,
            permissions = COALESCE($5, permissions)
         WHERE id = $1 RETURNING *",
    )
    .bind(id)
    .bind(name)
    .bind(color.is_some())
    .bind(color.flatten())
    .bind(req.permissions.map(|p| p.0))
    .fetch_one(&state.db)
    .await?;
    let new = row.into_api();
    let changed: Vec<&str> = [(new.name != role.name, "name"), (new.color != role.color, "color"), (new.permissions != role.permissions, "permissions")]
        .into_iter()
        .filter_map(|(c, k)| c.then_some(k))
        .collect();
    if !changed.is_empty() {
        super::audit::log(&state, access.server.id, Some(auth.user.id), AuditAction::RoleUpdated, Some(&new.name), None, Some(&changed.join(","))).await;
    }
    broadcast_roles(&state, &access.server).await?;
    Ok(Json(new))
}

/// `DELETE /api/roles/{id}`
pub async fn delete(State(state): State<AppState>, auth: AuthUser, Path(id): Path<Uuid>) -> AppResult<StatusCode> {
    let (access, role) = access_for_role(&state, id, auth.user.id).await?;
    if role.is_default() {
        return Err(AppError::bad_request("default_role", ts!("@herkes rolü silinemez.", "The @herkes role can't be deleted.")));
    }
    check_above(&access, &role)?;
    sqlx::query("DELETE FROM roles WHERE id = $1").bind(id).execute(&state.db).await?;
    super::audit::log(&state, access.server.id, Some(auth.user.id), AuditAction::RoleDeleted, Some(&role.name), None, None).await;
    broadcast_roles(&state, &access.server).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `PUT /api/servers/{id}/roles/order`
pub async fn reorder(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(server_id): Path<Uuid>,
    Json(req): Json<RoleOrder>,
) -> AppResult<Json<Vec<Role>>> {
    let access = Access::require(&state.db, server_id, auth.user.id, Perm::ManageRoles).await?;
    let current: Vec<&Role> = access.roles.iter().filter(|r| !r.is_default()).collect();
    let complete = req.role_ids.len() == current.len() && current.iter().all(|r| req.role_ids.contains(&r.id));
    if !complete {
        return Err(AppError::conflict("roles_changed", ts!("Roller bu arada değişti. Yeniden dene.", "Roles changed in the meantime. Try again.")));
    }
    // Yönetemediği rollerin yeri aynı kalmalı.
    if current.iter().zip(&req.role_ids).any(|(r, id)| r.id != *id && !access.is_above(r)) {
        return Err(AppError::forbidden(ts!("Kendi rolünün üstündeki sırayı değiştiremezsin.", "You can't reorder roles above your own.")));
    }
    sqlx::query(
        "UPDATE roles SET position = cardinality($2::uuid[]) + 1 - array_position($2, id)
         WHERE server_id = $1 AND id = ANY($2)",
    )
    .bind(server_id)
    .bind(&req.role_ids)
    .execute(&state.db)
    .await?;
    Ok(Json(broadcast_roles(&state, &access.server).await?))
}

/// Üyeye verilecek ya da alınacak rolü denetler.
async fn check_assign(state: &AppState, actor: Uuid, server_id: Uuid, user_id: Uuid, role_id: Uuid) -> AppResult<Access> {
    let access = Access::require(&state.db, server_id, actor, Perm::ManageRoles).await?;
    let role = access.role(role_id)?;
    if role.is_default() {
        return Err(AppError::bad_request("default_role", ts!("@herkes rolü zaten herkeste var.", "Everyone already has the @herkes role.")));
    }
    check_above(&access, role)?;
    check_grant(&access, Permissions::NONE, role.permissions)?;
    ServerRow::for_member(&state.db, server_id, user_id).await.map_err(|_| AppError::not_found(ts!("Üye bulunamadı.", "Member not found.")))?;
    Ok(access)
}

/// `PUT /api/servers/{id}/members/{user}/roles/{role}`
pub async fn assign(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((server_id, user_id, role_id)): Path<(Uuid, Uuid, Uuid)>,
) -> AppResult<Json<Member>> {
    let access = check_assign(&state, auth.user.id, server_id, user_id, role_id).await?;
    let added = sqlx::query("INSERT INTO member_roles (server_id, user_id, role_id) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING")
        .bind(server_id)
        .bind(user_id)
        .bind(role_id)
        .execute(&state.db)
        .await?;
    if added.rows_affected() > 0 {
        let name = access.role(role_id)?.name.clone();
        super::audit::log(&state, server_id, Some(auth.user.id), AuditAction::RoleGiven, Some(&name), Some(user_id), None).await;
    }
    let member = broadcast_member(&state, &access.server, user_id).await?;
    sync_channels(&state, &access.server, Some(user_id)).await?;
    Ok(Json(member))
}

/// `DELETE /api/servers/{id}/members/{user}/roles/{role}`
pub async fn unassign(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((server_id, user_id, role_id)): Path<(Uuid, Uuid, Uuid)>,
) -> AppResult<Json<Member>> {
    let access = check_assign(&state, auth.user.id, server_id, user_id, role_id).await?;
    let removed = sqlx::query("DELETE FROM member_roles WHERE user_id = $1 AND role_id = $2")
        .bind(user_id)
        .bind(role_id)
        .execute(&state.db)
        .await?;
    if removed.rows_affected() > 0 {
        let name = access.role(role_id)?.name.clone();
        super::audit::log(&state, server_id, Some(auth.user.id), AuditAction::RoleTaken, Some(&name), Some(user_id), None).await;
    }
    let member = broadcast_member(&state, &access.server, user_id).await?;
    sync_channels(&state, &access.server, Some(user_id)).await?;
    Ok(Json(member))
}
