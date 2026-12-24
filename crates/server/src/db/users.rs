use chrono::{DateTime, Utc};
use shared::{Density, Layout, Me, NotifyLevel, Presence, PublicUser, Settings, Status, Theme};
use sqlx::PgPool;
use uuid::Uuid;

use crate::hub::Hub;

/// `users` tablosundaki bir satır.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct UserRow {
    pub id: Uuid,
    pub username: String,
    pub email: String,
    pub password_hash: String,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub about: String,
    pub status: String,
    pub custom_status: Option<String>,
    pub layout: String,
    pub theme: String,
    pub font_scale: f32,
    pub density: String,
    pub locale: String,
    pub show_typing: bool,
    pub send_read_receipts: bool,
    pub notify_level: String,
    pub created_at: DateTime<Utc>,
    pub suspended_at: Option<DateTime<Utc>>,
}

impl UserRow {
    pub async fn find(db: &PgPool, id: Uuid) -> sqlx::Result<Option<Self>> {
        sqlx::query_as("SELECT * FROM users WHERE id = $1 AND deleted_at IS NULL")
            .bind(id)
            .fetch_optional(db)
            .await
    }

    /// Kullanıcı adı ya da e-posta ile arar (büyük/küçük harf duyarsız).
    pub async fn find_by_login(db: &PgPool, login: &str) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(
            "SELECT * FROM users
             WHERE (lower(username) = lower($1) OR lower(email) = lower($1))
               AND deleted_at IS NULL",
        )
        .bind(login)
        .fetch_optional(db)
        .await
    }

    pub fn status(&self) -> Status {
        Status::parse(&self.status).unwrap_or(Status::Online)
    }

    /// Kullanıcının kendisine dönen tam bilgi.
    pub fn to_me(&self) -> Me {
        Me {
            id: self.id,
            username: self.username.clone(),
            email: self.email.clone(),
            display_name: self.display_name.clone(),
            avatar_url: self.avatar_url.clone(),
            about: self.about.clone(),
            status: self.status(),
            custom_status: self.custom_status.clone(),
            settings: Settings {
                layout: Layout::parse(&self.layout).unwrap_or_default(),
                theme: Theme::parse(&self.theme).unwrap_or(Theme::Dark),
                font_scale: self.font_scale,
                density: Density::parse(&self.density).unwrap_or(Density::Cozy),
                locale: self.locale.clone(),
                show_typing: self.show_typing,
                send_read_receipts: self.send_read_receipts,
                notify_level: NotifyLevel::parse(&self.notify_level).unwrap_or(NotifyLevel::All),
            },
            created_at: self.created_at,
            is_admin: crate::routes::admin::is_admin(&self.username),
        }
    }

    /// Başkalarının gördüğü durum: hiç bağlantısı yoksa ya da görünmezse çevrimdışı.
    pub fn presence(&self, hub: &Hub) -> Presence {
        if !hub.is_online(self.id) {
            return Presence::Offline;
        }
        match self.status() {
            Status::Online => Presence::Online,
            Status::Idle => Presence::Idle,
            Status::Dnd => Presence::Dnd,
            Status::Invisible => Presence::Offline,
        }
    }

    /// Başkalarının gördüğü profil. E-posta ve ayarlar dahil değildir.
    pub fn to_public(&self, hub: &Hub) -> PublicUser {
        let presence = self.presence(hub);
        PublicUser {
            id: self.id,
            username: self.username.clone(),
            display_name: self.display_name.clone(),
            avatar_url: self.avatar_url.clone(),
            about: self.about.clone(),
            presence,
            custom_status: self.custom_status.clone(),
        }
    }
}
