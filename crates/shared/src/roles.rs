//! Roller, izinler ve moderasyon. İzin hesabı burada bir kez yazılır; sunucu
//! kontrol ederken, uygulama da düğmeleri gösterirken aynı fonksiyonları kullanır.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{Channel, ChannelKind, normalize_channel_name, search_key};

pub const ROLE_NAME_MAX: usize = 50;
pub const ROLES_PER_SERVER: usize = 50;
pub const BAN_REASON_MAX: usize = 300;
/// Zaman aşımı en fazla 28 gün.
pub const TIMEOUT_MAX_MINUTES: i64 = 28 * 24 * 60;

/// Tek bir izin. Değeri, `Permissions` içindeki bitidir; veritabanında saklandığı
/// için mevcut değerler değiştirilmemeli, yenisi sona eklenmeli.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i64)]
pub enum Perm {
    /// Bütün izinler; kanal kısıtlamaları da uygulanmaz.
    Administrator = 1 << 0,
    ManageServer = 1 << 1,
    ManageRoles = 1 << 2,
    ManageChannels = 1 << 3,
    KickMembers = 1 << 4,
    BanMembers = 1 << 5,
    /// Susturma ve zaman aşımı.
    MuteMembers = 1 << 6,
    CreateInvite = 1 << 7,
    ViewChannels = 1 << 8,
    SendMessages = 1 << 9,
    AttachFiles = 1 << 10,
    AddReactions = 1 << 11,
    /// @herkes ve @rol.
    MentionEveryone = 1 << 12,
    ManageMessages = 1 << 13,
    PublishAnnouncements = 1 << 14,
}

impl Perm {
    pub const ALL: &'static [Perm] = &[
        Perm::Administrator,
        Perm::ManageServer,
        Perm::ManageRoles,
        Perm::ManageChannels,
        Perm::KickMembers,
        Perm::BanMembers,
        Perm::MuteMembers,
        Perm::CreateInvite,
        Perm::ViewChannels,
        Perm::SendMessages,
        Perm::AttachFiles,
        Perm::AddReactions,
        Perm::MentionEveryone,
        Perm::ManageMessages,
        Perm::PublishAnnouncements,
    ];

    /// Tek bir kanalda ayrıca açılıp kapatılabilen izinler.
    pub const CHANNEL: &'static [Perm] = &[
        Perm::ViewChannels,
        Perm::SendMessages,
        Perm::AttachFiles,
        Perm::AddReactions,
        Perm::MentionEveryone,
        Perm::ManageMessages,
        Perm::PublishAnnouncements,
    ];
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Permissions(pub i64);

impl Permissions {
    pub const NONE: Permissions = Permissions(0);

    pub fn of(list: &[Perm]) -> Self {
        Permissions(list.iter().fold(0, |bits, p| bits | *p as i64))
    }

    pub fn all() -> Self {
        Self::of(Perm::ALL)
    }

    /// Yeni sunucuda @herkes rolünün izinleri.
    pub fn default_role() -> Self {
        Self::of(&[
            Perm::CreateInvite,
            Perm::ViewChannels,
            Perm::SendMessages,
            Perm::AttachFiles,
            Perm::AddReactions,
            Perm::MentionEveryone,
        ])
    }

    pub fn has(self, p: Perm) -> bool {
        self.0 & p as i64 != 0
    }

    pub fn contains(self, other: Permissions) -> bool {
        other.0 & !self.0 == 0
    }

    pub fn with(self, p: Perm, on: bool) -> Self {
        Permissions(if on { self.0 | p as i64 } else { self.0 & !(p as i64) })
    }

    fn apply(self, allow: Permissions, deny: Permissions) -> Self {
        Permissions(self.0 & !deny.0 | allow.0)
    }
}

impl std::ops::BitOr for Permissions {
    type Output = Self;
    fn bitor(self, o: Self) -> Self {
        Permissions(self.0 | o.0)
    }
}

impl std::ops::BitAnd for Permissions {
    type Output = Self;
    fn bitand(self, o: Self) -> Self {
        Permissions(self.0 & o.0)
    }
}

impl std::ops::BitXor for Permissions {
    type Output = Self;
    fn bitxor(self, o: Self) -> Self {
        Permissions(self.0 ^ o.0)
    }
}

/// Her sunucunun, herkeste olan bir varsayılan rolü vardır (@herkes); id'si sunucununkiyle aynıdır.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Role {
    pub id: Uuid,
    pub server_id: Uuid,
    pub name: String,
    /// "#rrggbb"
    pub color: Option<String>,
    pub permissions: Permissions,
    /// Büyük olan üsttedir; varsayılan rol 0.
    pub position: i32,
}

impl Role {
    pub fn is_default(&self) -> bool {
        self.id == self.server_id
    }

    /// Mesajda yazılışı: "Takım Lideri" → `takim-lideri`.
    pub fn handle(&self) -> String {
        role_handle(&self.name)
    }
}

/// Rol adlarını karşılaştırmak ve "@takım-lideri" diye anmak için.
pub fn role_handle(name: &str) -> String {
    search_key(&normalize_channel_name(name))
}

/// "#rrggbb" biçiminde mi? Değer sayfadaki stile yazıldığı için sıkı kontrol edilir.
pub fn is_color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

/// Bir kanalda bir role verilen ya da alınan izinler.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Override {
    pub role_id: Uuid,
    pub allow: Permissions,
    pub deny: Permissions,
}

/// Üyenin sunucudaki yeri: rolleri ve susturulmuş olup olmadığı.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Standing {
    pub is_owner: bool,
    /// Varsayılan rol hariç.
    pub roles: Vec<Uuid>,
    /// Süresiz susturma.
    pub muted: bool,
    /// Zaman aşımının bitişi.
    pub timeout_until: Option<DateTime<Utc>>,
}

impl Standing {
    fn roles<'a>(&'a self, roles: &'a [Role]) -> impl Iterator<Item = &'a Role> {
        roles.iter().filter(|r| r.is_default() || self.roles.contains(&r.id))
    }

    /// En üstteki rolünün sırası. Sunucu sahibi herkesin üstündedir.
    pub fn top(&self, roles: &[Role]) -> i32 {
        if self.is_owner { i32::MAX } else { self.roles(roles).map(|r| r.position).max().unwrap_or(0) }
    }

    /// Adının rengi: rengi olan en üstteki rolünden.
    pub fn color<'a>(&'a self, roles: &'a [Role]) -> Option<&'a str> {
        self.roles(roles).filter(|r| r.color.is_some()).max_by_key(|r| r.position)?.color.as_deref()
    }

    pub fn is_silenced(&self, now: DateTime<Utc>) -> bool {
        self.muted || self.timeout_until.is_some_and(|t| t > now)
    }

    /// Sunucu genelindeki izinler.
    pub fn permissions(&self, roles: &[Role], now: DateTime<Utc>) -> Permissions {
        let base = self.roles(roles).fold(Permissions::NONE, |p, r| p | r.permissions);
        if self.is_owner || base.has(Perm::Administrator) {
            return Permissions::all();
        }
        self.silence(base, now)
    }

    /// Bir kanaldaki izinler. Kanalı göremeyenin orada hiçbir izni yoktur.
    pub fn in_channel(&self, roles: &[Role], channel: &Channel, now: DateTime<Utc>) -> Permissions {
        let base = self.permissions(roles, now);
        if base.has(Perm::Administrator) {
            return base;
        }
        // Özel kanal: görmek için rollerinden birine orada ayrıca izin verilmiş olmalı.
        let mut p = base.with(Perm::ViewChannels, base.has(Perm::ViewChannels) && !channel.is_private);
        // Önce @herkes, sonra diğer roller; roller çelişirse izin veren kazanır.
        for default in [true, false] {
            let (mut allow, mut deny) = (Permissions::NONE, Permissions::NONE);
            for r in self.roles(roles).filter(|r| r.is_default() == default) {
                for o in channel.overrides.iter().filter(|o| o.role_id == r.id) {
                    allow = allow | o.allow;
                    deny = deny | o.deny;
                }
            }
            p = p.apply(allow, deny);
        }
        if !p.has(Perm::ViewChannels) {
            return Permissions::NONE;
        }
        self.silence(p, now)
    }

    /// Susturulan üye sadece okuyabilir.
    fn silence(&self, p: Permissions, now: DateTime<Utc>) -> Permissions {
        if self.is_silenced(now) { p & Permissions::of(&[Perm::ViewChannels]) } else { p }
    }

    /// Bu üyeye (atma, yasaklama, susturma) işlem yapabilecek kadar üstte mi?
    pub fn outranks(&self, other: &Standing, roles: &[Role]) -> bool {
        !other.is_owner && self.top(roles) > other.top(roles)
    }
}

/// Bu izinlerle kanala mesaj yazılabilir mi?
pub fn can_write(p: Permissions, kind: ChannelKind) -> bool {
    p.has(Perm::SendMessages)
        && match kind {
            ChannelKind::Text => true,
            ChannelKind::Announcement => p.has(Perm::PublishAnnouncements),
            ChannelKind::Voice => false,
        }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateRole {
    pub name: String,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub permissions: Permissions,
}

/// Gönderilmeyen alanlar değişmez; `color: null` rengi kaldırır.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateRole {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", with = "crate::double_option")]
    pub color: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permissions: Option<Permissions>,
}

/// `PUT /api/servers/{id}/roles/order`: varsayılan rol hariç bütün roller, en üstteki önce.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoleOrder {
    pub role_ids: Vec<Uuid>,
}

/// `PUT /api/servers/{id}/members/{user}/mute`
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MuteMember {
    /// Zaman aşımının süresi. None: süresiz susturma.
    #[serde(default)]
    pub minutes: Option<i64>,
}

/// `PUT /api/servers/{id}/bans/{user}`
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BanMember {
    #[serde(default)]
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ban {
    pub user: crate::MessageAuthor,
    pub reason: String,
    /// Yasaklayan kişi; hesabı silindiyse boş.
    pub banned_by: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[cfg(test)]
mod tests {
    use super::*;

    const SERVER: Uuid = Uuid::from_u128(1);
    const MOD: Uuid = Uuid::from_u128(2);
    const TEAM: Uuid = Uuid::from_u128(3);

    fn role(id: Uuid, position: i32, perms: &[Perm]) -> Role {
        Role { id, server_id: SERVER, name: "x".into(), color: None, permissions: Permissions::of(perms), position }
    }

    fn roles() -> Vec<Role> {
        let mut default = role(SERVER, 0, &[]);
        default.permissions = Permissions::default_role();
        vec![default, role(TEAM, 1, &[]), role(MOD, 2, &[Perm::KickMembers, Perm::ManageMessages])]
    }

    fn member(roles: &[Uuid]) -> Standing {
        Standing { roles: roles.to_vec(), ..Default::default() }
    }

    fn channel(is_private: bool, overrides: Vec<(Uuid, &[Perm], &[Perm])>) -> Channel {
        Channel {
            id: Uuid::from_u128(9),
            server_id: SERVER,
            category_id: None,
            name: "genel".into(),
            kind: ChannelKind::Text,
            topic: None,
            is_private,
            position: 0,
            overrides: overrides
                .into_iter()
                .map(|(role_id, a, d)| Override { role_id, allow: Permissions::of(a), deny: Permissions::of(d) })
                .collect(),
        }
    }

    #[test]
    fn server_permissions() {
        let (r, now) = (roles(), Utc::now());
        assert!(!member(&[]).permissions(&r, now).has(Perm::KickMembers));
        assert!(member(&[MOD]).permissions(&r, now).has(Perm::KickMembers));
        let owner = Standing { is_owner: true, ..Default::default() };
        assert_eq!(owner.permissions(&r, now), Permissions::all());
        let mut r = r;
        r[1].permissions = Permissions::of(&[Perm::Administrator]);
        assert_eq!(member(&[TEAM]).permissions(&r, now), Permissions::all());
    }

    #[test]
    fn private_channels() {
        let (r, now) = (roles(), Utc::now());
        let c = channel(true, vec![(TEAM, &[Perm::ViewChannels], &[])]);
        assert_eq!(member(&[]).in_channel(&r, &c, now), Permissions::NONE);
        assert_eq!(member(&[MOD]).in_channel(&r, &c, now), Permissions::NONE);
        assert!(member(&[TEAM]).in_channel(&r, &c, now).has(Perm::SendMessages));
        let owner = Standing { is_owner: true, ..Default::default() };
        assert!(owner.in_channel(&r, &c, now).has(Perm::ViewChannels));
    }

    #[test]
    fn role_allow_beats_everyone_deny() {
        let (r, now) = (roles(), Utc::now());
        let c = channel(false, vec![(SERVER, &[], &[Perm::SendMessages]), (TEAM, &[Perm::SendMessages], &[]), (MOD, &[], &[Perm::SendMessages])]);
        assert!(!member(&[]).in_channel(&r, &c, now).has(Perm::SendMessages));
        assert!(member(&[]).in_channel(&r, &c, now).has(Perm::ViewChannels));
        assert!(member(&[TEAM]).in_channel(&r, &c, now).has(Perm::SendMessages));
        assert!(member(&[TEAM, MOD]).in_channel(&r, &c, now).has(Perm::SendMessages));
    }

    #[test]
    fn silenced_members_only_read() {
        let (r, now, c) = (roles(), Utc::now(), channel(false, vec![]));
        let mut m = member(&[MOD]);
        m.timeout_until = Some(now + chrono::Duration::minutes(5));
        assert_eq!(m.in_channel(&r, &c, now), Permissions::of(&[Perm::ViewChannels]));
        assert!(!m.permissions(&r, now).has(Perm::KickMembers));
        assert!(m.in_channel(&r, &c, now + chrono::Duration::minutes(6)).has(Perm::SendMessages));
        m = Standing { muted: true, ..member(&[]) };
        assert!(!m.in_channel(&r, &c, now).has(Perm::SendMessages));
    }

    #[test]
    fn hierarchy() {
        let r = roles();
        let owner = Standing { is_owner: true, ..Default::default() };
        assert!(member(&[MOD]).outranks(&member(&[TEAM]), &r));
        assert!(!member(&[MOD]).outranks(&member(&[MOD]), &r));
        assert!(!member(&[MOD]).outranks(&owner, &r));
        assert!(owner.outranks(&member(&[MOD]), &r));
        assert!(!owner.outranks(&owner, &r));
    }

    #[test]
    fn announcements() {
        let p = Permissions::default_role();
        assert!(can_write(p, ChannelKind::Text));
        assert!(!can_write(p, ChannelKind::Announcement));
        assert!(can_write(p.with(Perm::PublishAnnouncements, true), ChannelKind::Announcement));
        assert!(!can_write(Permissions::all(), ChannelKind::Voice));
    }

    #[test]
    fn handles_and_colors() {
        assert_eq!(role_handle("Takım Lideri"), "takim-lideri");
        assert_eq!(role_handle("IT"), role_handle("it"));
        assert!(is_color("#12abEF"));
        assert!(!is_color("#12abE"));
        assert!(!is_color("red;}xx"));
        assert!(!is_color("#12ab;;"));
    }
}
