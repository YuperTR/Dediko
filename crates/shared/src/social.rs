//! Arkadaşlık, engelleme ve sunucu dışı sohbetler (DM).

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
        /// 11. günde.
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
    pub members: Vec<PublicUser>,
    pub last_message: Option<Message>,
}

impl Conversation {
    /// Listede ve başlıkta görünen ad.
    pub fn title(&self) -> String {
        self.name
            .clone()
            .unwrap_or_else(|| self.members.iter().map(PublicUser::name).collect::<Vec<_>>().join(", "))
    }

    /// Listede görünen son mesaj, tek satır. Kendi mesajım "Sen: " ile başlar.
    pub fn preview(&self, me: Option<Uuid>) -> Option<String> {
        let m = self.last_message.as_ref()?;
        let who = if Some(m.author.id) == me { "Sen: " } else { "" };
        Some(format!("{who}{}", m.content.lines().next().unwrap_or_default()))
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

/// `GET /api/users/search?q=...`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserSearchQuery {
    pub q: String,
}
