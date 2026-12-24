//! Grup sohbetleri. Mesajları DM ve kanallarla aynı uç noktalardan geçer.

use shared::t;
use shared::ts;
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use shared::{Conversation, ConversationKind, CreateGroup, GROUP_MEMBERS_MAX, GROUP_NAME_MAX, ServerEvent, UpdateGroup};
use uuid::Uuid;

use super::messages::send_conversation;
use crate::{
    AppState,
    auth::AuthUser,
    db::social,
    error::{AppError, AppResult, check_len},
};

struct Group {
    id: Uuid,
    owner: Uuid,
    members: Vec<Uuid>,
}

/// Üyesi olduğum grup; değilsem 404.
async fn load(state: &AppState, id: Uuid, me: Uuid) -> AppResult<Group> {
    let members = social::conversation_member_ids(&state.db, id).await?;
    match social::conversation_info(&state.db, id).await? {
        Some((ConversationKind::GroupDm, owner)) if members.contains(&me) => Ok(Group { id, owner, members }),
        _ => Err(AppError::not_found(ts!("Grup bulunamadı.", "Group not found."))),
    }
}

fn clean_name(name: &str) -> AppResult<Option<String>> {
    let name = name.trim();
    check_len(name, GROUP_NAME_MAX, ts!("Grup adı", "Group name"))?;
    Ok((!name.is_empty()).then(|| name.to_owned()))
}

async fn view(state: &AppState, id: Uuid, me: Uuid) -> AppResult<Json<Conversation>> {
    let c = social::conversations(&state.db, &state.hub, me, Some(id)).await?.pop();
    c.map(Json).ok_or_else(|| AppError::not_found(ts!("Grup bulunamadı.", "Group not found.")))
}

/// `POST /api/groups`
pub async fn create(State(state): State<AppState>, auth: AuthUser, Json(req): Json<CreateGroup>) -> AppResult<(StatusCode, Json<Conversation>)> {
    let me = auth.user.id;
    let name = clean_name(&req.name)?;
    let mut members = req.user_ids;
    members.retain(|id| *id != me);
    members.sort();
    members.dedup();
    if members.is_empty() || members.len() >= GROUP_MEMBERS_MAX {
        return Err(AppError::bad_request("invalid_members", t!("Grupta seninle birlikte 2-{GROUP_MEMBERS_MAX} kişi olmalı.", "A group needs 2-{GROUP_MEMBERS_MAX} people, including you.")));
    }
    for id in &members {
        check_friend(&state, me, *id).await?;
    }
    members.push(me);
    let mut tx = state.db.begin().await?;
    let id: Uuid = sqlx::query_scalar("INSERT INTO conversations (kind, name, created_by) VALUES ('group_dm', $1, $2) RETURNING id")
        .bind(name)
        .bind(me)
        .fetch_one(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO conversation_members (conversation_id, user_id) SELECT $1, unnest($2::uuid[])")
        .bind(id)
        .bind(&members)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    send_conversation(&state, id, &members).await?;
    Ok((StatusCode::CREATED, view(&state, id, me).await?))
}

async fn check_friend(state: &AppState, me: Uuid, other: Uuid) -> AppResult<()> {
    if !social::are_friends(&state.db, me, other).await? {
        return Err(AppError::forbidden(ts!("Gruba sadece arkadaşlarını ekleyebilirsin.", "You can only add your friends to a group.")));
    }
    Ok(())
}

/// `PATCH /api/groups/{id}`: her üye adını değiştirebilir.
pub async fn rename(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateGroup>,
) -> AppResult<Json<Conversation>> {
    let group = load(&state, id, auth.user.id).await?;
    sqlx::query("UPDATE conversations SET name = $2 WHERE id = $1").bind(id).bind(clean_name(&req.name)?).execute(&state.db).await?;
    send_conversation(&state, id, &group.members).await?;
    view(&state, id, auth.user.id).await
}

/// `PUT /api/groups/{id}/members/{user}`: her üye kendi arkadaşını ekleyebilir.
pub async fn add(State(state): State<AppState>, auth: AuthUser, Path((id, user)): Path<(Uuid, Uuid)>) -> AppResult<Json<Conversation>> {
    let mut group = load(&state, id, auth.user.id).await?;
    if !group.members.contains(&user) {
        check_friend(&state, auth.user.id, user).await?;
        if group.members.len() >= GROUP_MEMBERS_MAX {
            return Err(AppError::bad_request("group_full", t!("Bir grupta en fazla {GROUP_MEMBERS_MAX} kişi olabilir.", "A group can have at most {GROUP_MEMBERS_MAX} people.")));
        }
        sqlx::query("INSERT INTO conversation_members (conversation_id, user_id) VALUES ($1, $2) ON CONFLICT DO NOTHING")
            .bind(id)
            .bind(user)
            .execute(&state.db)
            .await?;
        group.members.push(user);
        send_conversation(&state, id, &group.members).await?;
    }
    view(&state, id, auth.user.id).await
}

/// `DELETE /api/groups/{id}/members/{user}`: kendisi ayrılır; yöneten kişi başkasını da çıkarabilir.
pub async fn remove(State(state): State<AppState>, auth: AuthUser, Path((id, user)): Path<(Uuid, Uuid)>) -> AppResult<StatusCode> {
    let me = auth.user.id;
    let group = load(&state, id, me).await?;
    if user != me && group.owner != me {
        return Err(AppError::forbidden(ts!("Gruptan sadece grubu yöneten kişi birini çıkarabilir.", "Only the group owner can remove someone.")));
    }
    if !group.members.contains(&user) {
        return Err(AppError::not_found(ts!("Üye bulunamadı.", "Member not found.")));
    }
    let rest: Vec<Uuid> = group.members.into_iter().filter(|m| *m != user).collect();
    let mut tx = state.db.begin().await?;
    sqlx::query("DELETE FROM conversation_members WHERE conversation_id = $1 AND user_id = $2")
        .bind(id)
        .bind(user)
        .execute(&mut *tx)
        .await?;
    match rest.first() {
        // Yöneten ayrıldıysa en eski üye devralır.
        Some(_) if group.owner == user => {
            sqlx::query(
                "UPDATE conversations SET created_by =
                    (SELECT user_id FROM conversation_members WHERE conversation_id = $1 ORDER BY joined_at, user_id LIMIT 1)
                 WHERE id = $1",
            )
            .bind(id)
            .execute(&mut *tx)
            .await?;
        }
        Some(_) => {}
        // Son kişi de ayrıldı: kimsenin göremeyeceği mesajlar kalmasın.
        None => {
            sqlx::query("DELETE FROM conversations WHERE id = $1").bind(id).execute(&mut *tx).await?;
        }
    }
    tx.commit().await?;
    state.hub.send_to_user(user, &ServerEvent::ConversationRemoved { conversation_id: group.id });
    super::voice::left_group(&state, id, user).await;
    send_conversation(&state, id, &rest).await?;
    Ok(StatusCode::NO_CONTENT)
}
