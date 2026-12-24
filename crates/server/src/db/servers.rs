use std::collections::HashMap;

use shared::ts;
use chrono::{DateTime, Utc};
use shared::{Category, Channel, ChannelKind, Invite, Member, Override, Permissions, ServerSummary};
use sqlx::{PgExecutor, PgPool};
use uuid::Uuid;

use super::{access::StandingRow, users::UserRow};
use crate::{
    error::{AppError, AppResult},
    hub::Hub,
};

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ServerRow {
    pub id: Uuid,
    pub name: String,
    pub icon_url: Option<String>,
    pub owner_id: Uuid,
    pub is_public: bool,
    pub description: String,
    pub created_at: DateTime<Utc>,
}

impl ServerRow {
    pub fn summary(&self) -> ServerSummary {
        ServerSummary {
            id: self.id,
            name: self.name.clone(),
            icon_url: self.icon_url.clone(),
            owner_id: self.owner_id,
        }
    }

    /// Kullanıcının üye olduğu sunucuyu getirir. Üye değilse 404:
    /// üye olmayanlar sunucunun var olup olmadığını bile öğrenmemeli.
    pub async fn for_member(db: &PgPool, server_id: Uuid, user_id: Uuid) -> AppResult<Self> {
        sqlx::query_as(
            "SELECT s.* FROM servers s
             JOIN server_members m ON m.server_id = s.id AND m.user_id = $2
             WHERE s.id = $1",
        )
        .bind(server_id)
        .bind(user_id)
        .fetch_optional(db)
        .await?
        .ok_or_else(|| AppError::not_found(ts!("Sunucu bulunamadı.", "Server not found.")))
    }

    /// Sunucuyu sadece sahibi için getirir. İzinle yapılabilen işler için `Access::require`.
    pub async fn for_owner(db: &PgPool, server_id: Uuid, user_id: Uuid) -> AppResult<Self> {
        let server = Self::for_member(db, server_id, user_id).await?;
        if server.owner_id != user_id {
            return Err(AppError::forbidden(ts!("Bu işlem için sunucu sahibi olmalısın.", "Only the server owner can do that.")));
        }
        Ok(server)
    }
}

pub async fn categories(db: &PgPool, server_id: Uuid) -> sqlx::Result<Vec<Category>> {
    let rows: Vec<CategoryRow> = sqlx::query_as("SELECT * FROM categories WHERE server_id = $1 ORDER BY position, name")
        .bind(server_id)
        .fetch_all(db)
        .await?;
    Ok(rows.into_iter().map(CategoryRow::into_api).collect())
}

/// Sunucunun bütün kanalları. Kullanıcıya gitmeden önce `Access::visible` ile süzülmeli.
pub async fn channels(db: &PgPool, server_id: Uuid) -> sqlx::Result<Vec<Channel>> {
    let rows: Vec<ChannelRow> = sqlx::query_as("SELECT * FROM channels WHERE server_id = $1 ORDER BY position, created_at")
        .bind(server_id)
        .fetch_all(db)
        .await?;
    with_overrides(db, rows).await
}

pub async fn channel(db: &PgPool, id: Uuid) -> sqlx::Result<Option<Channel>> {
    let row: Option<ChannelRow> = sqlx::query_as("SELECT * FROM channels WHERE id = $1").bind(id).fetch_optional(db).await?;
    Ok(with_overrides(db, row.into_iter().collect()).await?.pop())
}

async fn with_overrides(db: &PgPool, rows: Vec<ChannelRow>) -> sqlx::Result<Vec<Channel>> {
    let ids: Vec<Uuid> = rows.iter().map(|c| c.id).collect();
    let list: Vec<(Uuid, Uuid, i64, i64)> =
        sqlx::query_as("SELECT channel_id, role_id, allow, deny FROM channel_overrides WHERE channel_id = ANY($1) ORDER BY role_id")
            .bind(&ids)
            .fetch_all(db)
            .await?;
    let mut map: HashMap<Uuid, Vec<Override>> = HashMap::new();
    for (channel, role_id, allow, deny) in list {
        map.entry(channel).or_default().push(Override { role_id, allow: Permissions(allow), deny: Permissions(deny) });
    }
    Ok(rows.into_iter().map(|r| { let o = map.remove(&r.id).unwrap_or_default(); r.into_api(o) }).collect())
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct CategoryRow {
    pub id: Uuid,
    pub server_id: Uuid,
    pub name: String,
    pub position: i32,
}

impl CategoryRow {
    pub fn into_api(self) -> Category {
        Category { id: self.id, server_id: self.server_id, name: self.name, position: self.position }
    }
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ChannelRow {
    pub id: Uuid,
    pub server_id: Uuid,
    pub category_id: Option<Uuid>,
    pub name: String,
    pub kind: String,
    pub topic: Option<String>,
    pub is_private: bool,
    pub position: i32,
}

impl ChannelRow {
    fn into_api(self, overrides: Vec<Override>) -> Channel {
        Channel {
            id: self.id,
            server_id: self.server_id,
            category_id: self.category_id,
            name: self.name,
            kind: ChannelKind::parse(&self.kind).unwrap_or(ChannelKind::Text),
            topic: self.topic,
            is_private: self.is_private,
            position: self.position,
            overrides,
        }
    }
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct InviteRow {
    pub code: String,
    pub server_id: Uuid,
    pub created_by: Uuid,
    pub max_uses: Option<i32>,
    pub uses: i32,
    pub expires_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

impl InviteRow {
    pub fn into_api(self) -> Invite {
        Invite {
            code: self.code,
            server_id: self.server_id,
            created_by: self.created_by,
            max_uses: self.max_uses,
            uses: self.uses,
            expires_at: self.expires_at,
            created_at: self.created_at,
        }
    }

    /// Davet hâlâ kullanılabilir mi? Değilse kullanıcıya gösterilecek sebep.
    pub fn check_usable(&self) -> Result<(), &'static str> {
        if self.expires_at.is_some_and(|t| t <= Utc::now()) {
            return Err(ts!("Bu davetin süresi dolmuş.", "This invite has expired."));
        }
        if self.max_uses.is_some_and(|max| self.uses >= max) {
            return Err(ts!("Bu davet kullanım sınırına ulaşmış.", "This invite has reached its usage limit."));
        }
        Ok(())
    }
}

#[derive(Debug, sqlx::FromRow)]
struct MemberRow {
    #[sqlx(flatten)]
    user: UserRow,
    nickname: Option<String>,
    joined_at: DateTime<Utc>,
    #[sqlx(flatten)]
    standing: StandingRow,
}

/// `user`: verilirse sadece o üye.
async fn load_members(db: &PgPool, hub: &Hub, server: &ServerRow, user: Option<Uuid>) -> AppResult<Vec<Member>> {
    let rows: Vec<MemberRow> = sqlx::query_as(
        "SELECT u.*, m.nickname, m.joined_at, mu.user_id IS NOT NULL AS silenced, mu.until,
                ARRAY(SELECT r.role_id FROM member_roles r WHERE r.server_id = m.server_id AND r.user_id = m.user_id) AS role_ids
         FROM server_members m
         JOIN users u ON u.id = m.user_id
         LEFT JOIN server_mutes mu ON mu.server_id = m.server_id AND mu.user_id = m.user_id
         WHERE m.server_id = $1 AND u.deleted_at IS NULL AND ($2::uuid IS NULL OR m.user_id = $2)
         ORDER BY lower(coalesce(m.nickname, u.display_name, u.username))",
    )
    .bind(server.id)
    .bind(user)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| Member {
            standing: r.standing.into_api(r.user.id == server.owner_id),
            user: r.user.to_public(hub),
            nickname: r.nickname,
            joined_at: r.joined_at,
        })
        .collect())
}

pub async fn members(db: &PgPool, hub: &Hub, server: &ServerRow) -> AppResult<Vec<Member>> {
    load_members(db, hub, server, None).await
}

pub async fn member(db: &PgPool, hub: &Hub, server: &ServerRow, user_id: Uuid) -> AppResult<Member> {
    load_members(db, hub, server, Some(user_id)).await?.pop().ok_or_else(|| AppError::not_found(ts!("Üye bulunamadı.", "Member not found.")))
}

#[derive(Clone, Copy)]
pub enum Ordered {
    Categories,
    Channels,
}

/// Sunucudaki kategori ya da kanalların en büyük `position` değeri + 1.
pub async fn next_position<'e>(db: impl PgExecutor<'e>, table: Ordered, server_id: Uuid) -> sqlx::Result<i32> {
    // SQLx dinamik SQL metnini (SQL injection riski) kabul etmiyor; sabit iki sorgu.
    let sql = match table {
        Ordered::Categories => "SELECT COALESCE(MAX(position) + 1, 0) FROM categories WHERE server_id = $1",
        Ordered::Channels => "SELECT COALESCE(MAX(position) + 1, 0) FROM channels WHERE server_id = $1",
    };
    sqlx::query_scalar(sql).bind(server_id).fetch_one(db).await
}
