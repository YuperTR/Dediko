//! Arkadaşlık, engelleme ve DM sorguları.

use std::collections::HashMap;

use shared::{Conversation, ConversationKind, Presence, RelationKind, Relationship};
use sqlx::PgPool;
use uuid::Uuid;

use super::{
    messages::{self, MessageRow},
    users::UserRow,
};
use crate::{hub::Hub, select_messages};

/// İki kişiden biri diğerini engellemiş mi?
pub async fn blocked_between(db: &PgPool, a: Uuid, b: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM blocks
         WHERE (blocker_id = $1 AND blocked_id = $2) OR (blocker_id = $2 AND blocked_id = $1))",
    )
    .bind(a)
    .bind(b)
    .fetch_one(db)
    .await
}

#[derive(sqlx::FromRow)]
struct RelationRow {
    #[sqlx(flatten)]
    user: UserRow,
    kind: String,
}

impl RelationRow {
    fn into_api(self, hub: &Hub) -> Relationship {
        let kind = match self.kind.as_str() {
            "friend" => RelationKind::Friend,
            "incoming" => RelationKind::Incoming,
            "outgoing" => RelationKind::Outgoing,
            _ => RelationKind::Blocked,
        };
        let mut user = self.user.to_public(hub);
        if kind != RelationKind::Friend {
            user.presence = Presence::Offline;
            user.custom_status = None;
        }
        Relationship { user, kind }
    }
}

/// `me` kişisinin ilişkileri. `only` verilirse sadece o kişiyle olan.
pub async fn relationships(db: &PgPool, hub: &Hub, me: Uuid, only: Option<Uuid>) -> sqlx::Result<Vec<Relationship>> {
    let rows: Vec<RelationRow> = sqlx::query_as(
        "SELECT u.*, r.kind FROM (
            SELECT CASE WHEN user_a = $1 THEN user_b ELSE user_a END AS other,
                   CASE WHEN state = 'accepted' THEN 'friend'
                        WHEN requested_by = $1 THEN 'outgoing'
                        ELSE 'incoming' END AS kind
            FROM friendships WHERE user_a = $1 OR user_b = $1
            UNION ALL
            SELECT blocked_id, 'blocked' FROM blocks WHERE blocker_id = $1
         ) r JOIN users u ON u.id = r.other
         WHERE u.deleted_at IS NULL AND ($2::uuid IS NULL OR u.id = $2)
         ORDER BY lower(COALESCE(u.display_name, u.username))",
    )
    .bind(me)
    .bind(only)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|r| r.into_api(hub)).collect())
}

#[derive(sqlx::FromRow)]
struct ConversationRow {
    id: Uuid,
    kind: String,
    name: Option<String>,
    created_by: Uuid,
}

#[derive(sqlx::FromRow)]
struct MemberRow {
    conversation_id: Uuid,
    /// Aralarında engel var: çevrimiçi bilgisi gösterilmez.
    blocked: bool,
    #[sqlx(flatten)]
    user: UserRow,
}

/// `me` kişisinin sohbetleri, en son yazışılan en üstte. `only` verilirse sadece o sohbet.
/// Hiç mesaj yazılmamış birebir sohbet, onu açan dışında kimsenin listesinde görünmez.
pub async fn conversations(db: &PgPool, hub: &Hub, me: Uuid, only: Option<Uuid>) -> sqlx::Result<Vec<Conversation>> {
    let rows: Vec<ConversationRow> = sqlx::query_as(
        "SELECT c.id, c.kind, c.name, c.created_by
         FROM conversations c JOIN conversation_members cm ON cm.conversation_id = c.id AND cm.user_id = $1
         WHERE CASE WHEN $2::uuid IS NULL
                    THEN c.kind = 'group_dm' OR c.created_by = $1 OR EXISTS (SELECT 1 FROM messages m WHERE m.conversation_id = c.id)
                    ELSE c.id = $2 END",
    )
    .bind(me)
    .bind(only)
    .fetch_all(db)
    .await?;
    let ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();

    let others: Vec<MemberRow> = sqlx::query_as(
        "SELECT u.*, cm.conversation_id,
                EXISTS (SELECT 1 FROM blocks b WHERE (b.blocker_id = $2 AND b.blocked_id = u.id)
                                                  OR (b.blocker_id = u.id AND b.blocked_id = $2)) AS blocked
         FROM conversation_members cm JOIN users u ON u.id = cm.user_id
         WHERE cm.conversation_id = ANY($1) AND cm.user_id <> $2",
    )
    .bind(&ids)
    .bind(me)
    .fetch_all(db)
    .await?;
    let mut members: HashMap<Uuid, Vec<_>> = HashMap::new();
    for row in others {
        let mut user = row.user.to_public(hub);
        if row.blocked {
            user.presence = Presence::Offline;
            user.custom_status = None;
        }
        members.entry(row.conversation_id).or_default().push(user);
    }

    let last: Vec<MessageRow> = sqlx::query_as(select_messages!(
        "WHERE m.id IN (
            SELECT (SELECT x.id FROM messages x WHERE x.conversation_id = c AND x.deleted_at IS NULL AND x.thread_root IS NULL
                    ORDER BY x.id DESC LIMIT 1)
            FROM unnest($1::uuid[]) c)"
    ))
    .bind(&ids)
    .fetch_all(db)
    .await?;
    let mut last: HashMap<Uuid, _> = messages::load(db, last).await?.into_iter().map(|m| (m.channel_id, m)).collect();

    let mut list: Vec<Conversation> = rows
        .into_iter()
        .map(|r| Conversation {
            id: r.id,
            kind: ConversationKind::parse(&r.kind).unwrap_or(ConversationKind::Dm),
            name: r.name,
            owner_id: r.created_by,
            members: members.remove(&r.id).unwrap_or_default(),
            last_message: last.remove(&r.id),
        })
        .collect();
    list.sort_by_key(|c| std::cmp::Reverse(c.last_message.as_ref().map(|m| m.id)));
    Ok(list)
}

pub async fn conversation_member_ids(db: &PgPool, id: Uuid) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar("SELECT user_id FROM conversation_members WHERE conversation_id = $1")
        .bind(id)
        .fetch_all(db)
        .await
}

/// Sohbetin türü ve yöneticisi.
pub async fn conversation_info(db: &PgPool, id: Uuid) -> sqlx::Result<Option<(ConversationKind, Uuid)>> {
    let row: Option<(String, Uuid)> =
        sqlx::query_as("SELECT kind, created_by FROM conversations WHERE id = $1").bind(id).fetch_optional(db).await?;
    Ok(row.map(|(kind, owner)| (ConversationKind::parse(&kind).unwrap_or(ConversationKind::Dm), owner)))
}

pub async fn are_friends(db: &PgPool, a: Uuid, b: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM friendships WHERE user_a = LEAST($1, $2) AND user_b = GREATEST($1, $2) AND state = 'accepted')",
    )
    .bind(a)
    .bind(b)
    .fetch_one(db)
    .await
}

pub async fn group_ids(db: &PgPool, user: Uuid) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar(
        "SELECT c.id FROM conversations c JOIN conversation_members m ON m.conversation_id = c.id
         WHERE m.user_id = $1 AND c.kind = 'group_dm'",
    )
    .bind(user)
    .fetch_all(db)
    .await
}

/// Kullanıcının üye olduğu bütün sohbetler.
pub async fn conversation_ids(db: &PgPool, user: Uuid) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar("SELECT conversation_id FROM conversation_members WHERE user_id = $1").bind(user).fetch_all(db).await
}

/// İki kişi arasındaki birebir sohbet.
pub async fn find_dm(db: &PgPool, a: Uuid, b: Uuid) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar("SELECT id FROM conversations WHERE dm_a = LEAST($1, $2) AND dm_b = GREATEST($1, $2)")
        .bind(a)
        .bind(b)
        .fetch_optional(db)
        .await
}
