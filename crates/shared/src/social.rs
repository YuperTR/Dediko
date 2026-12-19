//! Arkadaşlık, engelleme ve sunucu dışı sohbetler (DM).

use crate::ts;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{Message, PublicUser, text_enum};

/// Kullanıcı aramasında en az bu kadar karakter yazılmalı.
pub const USER_SEARCH_MIN: usize = 2;
pub const USER_SEARCH_LIMIT: i64 = 20;

/// Benim bir kullanıcıyla ilişkim.
/// Karşı taraf beni engellediyse bu bana hiç bildirilmez.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RelationKind {
    Friend,
    /// O bana istek gönderdi.
    Incoming,
    /// Ben ona istek gönderdim.
    Outgoing,
    /// Ben onu engelledim.
    Blocked,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Relationship {
    /// Çevrimiçi bilgisi sadece arkadaşlarda doludur, diğerlerinde "çevrimdışı".
    pub user: PublicUser,
    pub kind: RelationKind,
}

text_enum! {
    ConversationKind {
        Dm => "dm",
        GroupDm => "group_dm",
    }
}

/// Sunucu dışı sohbet. İçeriği bakan kişiye göredir: `members` kendisini içermez.
/// Mesajları kanallarla aynı uç noktadan okunur ve yazılır: `/api/channels/{id}/messages`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Conversation {
    pub id: Uuid,
    pub kind: ConversationKind,
    /// Sadece grup DM'lerde.
    pub name: Option<String>,
    /// Grubu yöneten kişi (kuran ya da o ayrıldıysa yerine geçen).
    pub owner_id: Uuid,
    pub members: Vec<PublicUser>,
    pub last_message: Option<Message>,
}

impl Conversation {
    /// Listede ve başlıkta görünen ad.
    pub fn title(&self) -> String {
        match &self.name {
            Some(name) => name.clone(),
            None if self.members.is_empty() => ts!("Boş grup", "Empty group").into(),
            None => self.members.iter().map(PublicUser::name).collect::<Vec<_>>().join(", "),
        }
    }

    /// Listede görünen son mesaj, tek satır. Kendi mesajım "Sen: " ile başlar.
    pub fn preview(&self, me: Option<Uuid>) -> Option<String> {
        let m = self.last_message.as_ref()?;
        let who = if Some(m.author.id) == me { crate::ts!("Sen: ", "You: ") } else { "" };
        Some(format!("{who}{}", m.summary()))
    }

    /// Birebir sohbette karşıdaki kişi.
    pub fn peer(&self) -> Option<&PublicUser> {
        (self.kind == ConversationKind::Dm).then(|| self.members.first()).flatten()
    }
}

/// `POST /api/conversations`: kişiyle olan sohbeti açar, yoksa oluşturur.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenConversation {
    pub user_id: Uuid,
}

/// Grup sohbetinde en fazla kişi (kuran dahil).
pub const GROUP_MEMBERS_MAX: usize = 20;
pub const GROUP_NAME_MAX: usize = 50;

/// `POST /api/groups`: sadece arkadaşlar eklenebilir.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateGroup {
    pub name: String,
    pub user_ids: Vec<Uuid>,
}

/// `PATCH /api/groups/{id}`: boş ad, üyelerin adlarını gösterir.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateGroup {
    pub name: String,
}

/// `GET /api/users/search?q=...`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserSearchQuery {
    pub q: String,
}
