use chrono::{DateTime, Utc};
use shared::{Message, MessageAuthor};
use uuid::Uuid;

/// `messages` + yazarın `users` bilgileri.
#[derive(Debug, sqlx::FromRow)]
pub struct MessageRow {
    pub id: Uuid,
    /// Kanal ya da sohbet id'si.
    pub channel_id: Uuid,
    pub author_id: Uuid,
    pub content: String,
    pub edited_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub username: String,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
}

/// Mesaj sorgusunu ortak SELECT kısmıyla derleme anında birleştirir
/// (`&'static str` olur; SQLx'in dinamik SQL korumasına takılmaz).
#[macro_export]
macro_rules! select_messages {
    ($rest:literal) => {
        concat!(
            "SELECT m.id, COALESCE(m.channel_id, m.conversation_id) AS channel_id, m.author_id, m.content, m.edited_at, m.created_at,
                    u.username, u.display_name, u.avatar_url
             FROM messages m JOIN users u ON u.id = m.author_id ",
            $rest
        )
    };
}

impl MessageRow {
    pub fn into_api(self) -> Message {
        Message {
            id: self.id,
            channel_id: self.channel_id,
            author: MessageAuthor {
                id: self.author_id,
                username: self.username,
                display_name: self.display_name,
                avatar_url: self.avatar_url,
            },
            content: self.content,
            edited_at: self.edited_at,
            created_at: self.created_at,
        }
    }
}
