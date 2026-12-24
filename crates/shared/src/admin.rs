//! Yönetici paneli: uygulama geneli istatistikler, kullanıcılar ve sunucular.

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::ServerSummary;

/// İstatistiklerde gösterilen gün sayısı.
pub const ADMIN_DAYS: usize = 14;
/// Kullanıcı ve sunucu listesinin en fazla uzunluğu.
pub const ADMIN_PAGE: i64 = 100;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DayCount {
    pub day: NaiveDate,
    pub messages: i64,
    pub users: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdminStats {
    pub users: i64,
    pub online: i64,
    pub suspended: i64,
    pub new_users_week: i64,
    pub servers: i64,
    pub public_servers: i64,
    pub conversations: i64,
    pub messages: i64,
    pub messages_today: i64,
    pub attachments: i64,
    pub attachment_bytes: i64,
    /// Son `ADMIN_DAYS` gün, eskiden yeniye; mesajı olmayan gün de vardır.
    pub daily: Vec<DayCount>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdminUser {
    pub id: Uuid,
    pub username: String,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub email: String,
    pub created_at: DateTime<Utc>,
    pub online: bool,
    pub is_admin: bool,
    pub suspended: bool,
    pub servers: i64,
    pub messages: i64,
}

impl AdminUser {
    pub fn name(&self) -> &str {
        self.display_name.as_deref().unwrap_or(&self.username)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdminServer {
    pub server: ServerSummary,
    pub owner: String,
    pub is_public: bool,
    pub members: i64,
    pub messages: i64,
    pub created_at: DateTime<Utc>,
}

/// `GET /api/admin/users?q=` ve `/api/admin/servers?q=`
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AdminQuery {
    #[serde(default)]
    pub q: String,
}
