use chrono::{DateTime, Utc};
use shared::{Category, Channel, ChannelKind, Invite, Member, ServerDetail, ServerSummary};
use sqlx::{PgExecutor, PgPool};
use uuid::Uuid;

use super::users::UserRow;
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
        .ok_or_else(|| AppError::not_found("Sunucu bulunamadı."))
    }

    /// Sunucuyu sadece sahibi için getirir.
    // TODO(10. gün): "sunucuyu yönet" izni olan roller de geçebilecek.
    pub async fn for_owner(db: &PgPool, server_id: Uuid, user_id: Uuid) -> AppResult<Self> {
        let server = Self::for_member(db, server_id, user_id).await?;
        if server.owner_id != user_id {
            return Err(AppError::forbidden("Bu işlem için sunucu sahibi olmalısın."));
        }
        Ok(server)
    }

    pub async fn detail(&self, db: &PgPool) -> AppResult<ServerDetail> {
        let member_count: i64 = sqlx::query_scalar("SELECT count(*) FROM server_members WHERE server_id = $1")
            .bind(self.id)
            .fetch_one(db)
            .await?;
        let categories: Vec<CategoryRow> =
            sqlx::query_as("SELECT * FROM categories WHERE server_id = $1 ORDER BY position, name")
                .bind(self.id)
                .fetch_all(db)
                .await?;
        let channels: Vec<ChannelRow> =
            sqlx::query_as("SELECT * FROM channels WHERE server_id = $1 ORDER BY position, created_at")
                .bind(self.id)
                .fetch_all(db)
                .await?;
        Ok(ServerDetail {
            id: self.id,
            name: self.name.clone(),
            icon_url: self.icon_url.clone(),
            owner_id: self.owner_id,
            is_public: self.is_public,
            member_count,
            created_at: self.created_at,
            categories: categories.into_iter().map(CategoryRow::into_api).collect(),
            channels: channels.into_iter().map(ChannelRow::into_api).collect(),
        })
    }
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
    pub fn into_api(self) -> Channel {
        Channel {
            id: self.id,
            server_id: self.server_id,
            category_id: self.category_id,
            name: self.name,
            kind: ChannelKind::parse(&self.kind).unwrap_or(ChannelKind::Text),
            topic: self.topic,
            is_private: self.is_private,
            position: self.position,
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
            return Err("Bu davetin süresi dolmuş.");
        }
        if self.max_uses.is_some_and(|max| self.uses >= max) {
            return Err("Bu davet kullanım sınırına ulaşmış.");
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
}

pub async fn members(db: &PgPool, hub: &Hub, server: &ServerRow) -> AppResult<Vec<Member>> {
    let rows: Vec<MemberRow> = sqlx::query_as(
        "SELECT u.*, m.nickname, m.joined_at FROM server_members m
         JOIN users u ON u.id = m.user_id
         WHERE m.server_id = $1 AND u.deleted_at IS NULL
         ORDER BY lower(coalesce(m.nickname, u.display_name, u.username))",
    )
    .bind(server.id)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| Member {
            is_owner: r.user.id == server.owner_id,
            user: r.user.to_public(hub),
            nickname: r.nickname,
            joined_at: r.joined_at,
        })
        .collect())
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

/// Tek bir üye (katılma olayında gönderilmek için).
pub async fn member(db: &PgPool, hub: &Hub, server: &ServerRow, user_id: Uuid) -> AppResult<Member> {
    let r: MemberRow = sqlx::query_as(
        "SELECT u.*, m.nickname, m.joined_at FROM server_members m
         JOIN users u ON u.id = m.user_id
         WHERE m.server_id = $1 AND m.user_id = $2",
    )
    .bind(server.id)
    .bind(user_id)
    .fetch_one(db)
    .await?;
    Ok(Member {
        is_owner: r.user.id == server.owner_id,
        user: r.user.to_public(hub),
        nickname: r.nickname,
        joined_at: r.joined_at,
    })
}
