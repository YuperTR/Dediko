//! Bir üyenin bir sunucudaki yetkileri. Hesabın kendisi `shared::roles` içinde;
//! burada gereken veriler yüklenir ve kontrol edilir.

use shared::ts;
use std::collections::HashMap;

use chrono::{DateTime, Utc};
use shared::{Channel, Override, Perm, Permissions, Role, ServerDetail, Standing};
use sqlx::PgPool;
use uuid::Uuid;

use super::servers::{self, ServerRow};
use crate::error::{AppError, AppResult};

#[derive(sqlx::FromRow)]
pub struct RoleRow {
    id: Uuid,
    server_id: Uuid,
    name: String,
    color: Option<String>,
    permissions: i64,
    position: i32,
}

impl RoleRow {
    pub fn into_api(self) -> Role {
        Role {
            id: self.id,
            server_id: self.server_id,
            name: self.name,
            color: self.color,
            permissions: Permissions(self.permissions),
            position: self.position,
        }
    }
}

/// Üyenin rolleri ve susturması; `SELECT` sonuçlarına eklenir.
#[derive(Debug, sqlx::FromRow)]
pub struct StandingRow {
    role_ids: Vec<Uuid>,
    silenced: bool,
    until: Option<DateTime<Utc>>,
}

impl StandingRow {
    pub fn into_api(self, is_owner: bool) -> Standing {
        Standing {
            is_owner,
            roles: self.role_ids,
            muted: self.silenced && self.until.is_none(),
            // Süresi geçmiş zaman aşımı gösterilmez.
            timeout_until: self.until.filter(|t| *t > Utc::now()),
        }
    }
}

/// Sunucunun rolleri, en üstteki önce.
pub async fn roles(db: &PgPool, server_id: Uuid) -> sqlx::Result<Vec<Role>> {
    let rows: Vec<RoleRow> = sqlx::query_as("SELECT * FROM roles WHERE server_id = $1 ORDER BY position DESC, id")
        .bind(server_id)
        .fetch_all(db)
        .await?;
    Ok(rows.into_iter().map(RoleRow::into_api).collect())
}

/// Sunucudaki bütün üyelerin yetki durumu.
pub async fn standings(db: &PgPool, server: &ServerRow) -> sqlx::Result<HashMap<Uuid, Standing>> {
    #[derive(sqlx::FromRow)]
    struct Row {
        user_id: Uuid,
        #[sqlx(flatten)]
        standing: StandingRow,
    }
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT m.user_id, mu.user_id IS NOT NULL AS silenced, mu.until,
                ARRAY(SELECT r.role_id FROM member_roles r WHERE r.server_id = m.server_id AND r.user_id = m.user_id) AS role_ids
         FROM server_members m
         LEFT JOIN server_mutes mu ON mu.server_id = m.server_id AND mu.user_id = m.user_id
         WHERE m.server_id = $1",
    )
    .bind(server.id)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|r| (r.user_id, r.standing.into_api(r.user_id == server.owner_id))).collect())
}

/// Kanalı görebilen üyeler.
pub async fn viewers(db: &PgPool, server: &ServerRow, channel: &Channel) -> sqlx::Result<Vec<Uuid>> {
    let (roles, now) = (roles(db, server.id).await?, Utc::now());
    let members = standings(db, server).await?;
    Ok(members
        .into_iter()
        .filter(|(_, s)| s.in_channel(&roles, channel, now).has(Perm::ViewChannels))
        .map(|(id, _)| id)
        .collect())
}

/// Bir üyenin sunucudaki yetkileri.
pub struct Access {
    pub server: ServerRow,
    pub roles: Vec<Role>,
    pub standing: Standing,
}

impl Access {
    /// Üye değilse 404 (bkz. `ServerRow::for_member`).
    pub async fn load(db: &PgPool, server_id: Uuid, user_id: Uuid) -> AppResult<Self> {
        let server = ServerRow::for_member(db, server_id, user_id).await?;
        let roles = roles(db, server_id).await?;
        let standing = standings(db, &server).await?.remove(&user_id).ok_or_else(|| AppError::not_found(ts!("Sunucu bulunamadı.", "Server not found.")))?;
        Ok(Self { server, roles, standing })
    }

    /// Yetkiyi yükler ve izin yoksa 403 verir.
    pub async fn require(db: &PgPool, server_id: Uuid, user_id: Uuid, perm: Perm) -> AppResult<Self> {
        let access = Self::load(db, server_id, user_id).await?;
        if !access.can(perm) {
            return Err(AppError::forbidden(ts!("Bu işlem için yetkin yok.", "You don't have permission to do that.")));
        }
        Ok(access)
    }

    pub fn permissions(&self) -> Permissions {
        self.standing.permissions(&self.roles, Utc::now())
    }

    pub fn can(&self, perm: Perm) -> bool {
        self.permissions().has(perm)
    }

    pub fn in_channel(&self, channel: &Channel) -> Permissions {
        self.standing.in_channel(&self.roles, channel, Utc::now())
    }

    /// Rol, kendi en üst rolünün altında mı? Üsttekilere dokunulamaz.
    pub fn is_above(&self, role: &Role) -> bool {
        self.standing.top(&self.roles) > role.position
    }

    pub fn role(&self, id: Uuid) -> AppResult<&Role> {
        self.roles.iter().find(|r| r.id == id).ok_or_else(|| AppError::not_found(ts!("Rol bulunamadı.", "Role not found.")))
    }

    /// Kanal listesinden görebildiklerini bırakır.
    pub fn visible(&self, channels: Vec<Channel>) -> Vec<Channel> {
        channels.into_iter().filter(|c| self.in_channel(c).has(Perm::ViewChannels)).collect()
    }

    /// Sunucunun bu üyeye görünen hali.
    pub async fn detail(self, db: &PgPool) -> AppResult<ServerDetail> {
        let member_count: i64 = sqlx::query_scalar("SELECT count(*) FROM server_members WHERE server_id = $1")
            .bind(self.server.id)
            .fetch_one(db)
            .await?;
        let categories = servers::categories(db, self.server.id).await?;
        let channels = self.visible(servers::channels(db, self.server.id).await?);
        Ok(ServerDetail {
            id: self.server.id,
            name: self.server.name,
            icon_url: self.server.icon_url,
            owner_id: self.server.owner_id,
            is_public: self.server.is_public,
            description: self.server.description,
            member_count,
            created_at: self.server.created_at,
            categories,
            channels,
            roles: self.roles,
        })
    }
}

/// Kullanıcının bütün sunucularında görebildiği kanallar.
pub async fn visible_channels(db: &PgPool, user_id: Uuid) -> AppResult<Vec<Uuid>> {
    let ids: Vec<Uuid> =
        sqlx::query_scalar("SELECT server_id FROM server_members WHERE user_id = $1").bind(user_id).fetch_all(db).await?;
    let mut out = Vec::new();
    for id in ids {
        let access = Access::load(db, id, user_id).await?;
        out.extend(access.visible(servers::channels(db, id).await?).into_iter().map(|c| c.id));
    }
    Ok(out)
}

/// İstekle gelen kanal izinlerini temizler ve denetler. `old`: kanalın şimdiki izinleri.
/// Kimse kendisinde olmayan bir izni başkasına veremez ya da başkasından alamaz.
pub fn clean_overrides(access: &Access, mine: Permissions, old: &[Override], new: Vec<Override>) -> AppResult<Vec<Override>> {
    let allowed = Permissions::of(Perm::CHANNEL);
    let mut out: Vec<Override> = Vec::new();
    for o in new {
        access.role(o.role_id)?;
        let (allow, deny) = (o.allow & allowed, o.deny & allowed);
        if out.iter().any(|x| x.role_id == o.role_id) || (allow & deny) != Permissions::NONE {
            return Err(AppError::bad_request("invalid_permissions", ts!("Kanal izinleri geçersiz.", "Invalid channel permissions.")));
        }
        if (allow | deny) != Permissions::NONE {
            out.push(Override { role_id: o.role_id, allow, deny });
        }
    }
    let get = |list: &[Override], id: Uuid| {
        list.iter().find(|o| o.role_id == id).map_or((Permissions::NONE, Permissions::NONE), |o| (o.allow, o.deny))
    };
    for role in &access.roles {
        let ((a1, d1), (a2, d2)) = (get(old, role.id), get(&out, role.id));
        if !mine.contains((a1 ^ a2) | (d1 ^ d2)) {
            return Err(AppError::forbidden(ts!("Kendinde olmayan bir kanal iznini değiştiremezsin.", "You can't change a channel permission you don't have.")));
        }
    }
    Ok(out)
}
