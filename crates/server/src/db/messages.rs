use std::collections::HashMap;

use chrono::{DateTime, Utc};
use shared::{Attachment, LinkPreview, Message, MessageAuthor, Poll, PollOption, Reaction, Reply, RoleMention, THREAD_PEOPLE, ThreadSummary, Unread, VoiceNote, markdown};
use sqlx::PgPool;
use uuid::Uuid;

/// Yanıt alıntısında gösterilen en fazla karakter.
const REPLY_SUMMARY_MAX: usize = 140;

/// `messages` + yazarın ve yanıtlanan mesajın bilgileri. `load` ile API tipine çevrilir.
#[derive(Debug, sqlx::FromRow)]
pub struct MessageRow {
    pub id: Uuid,
    /// Kanal ya da sohbet id'si.
    pub channel_id: Uuid,
    pub server_id: Option<Uuid>,
    pub author_id: Uuid,
    pub content: String,
    pub edited_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    username: String,
    display_name: Option<String>,
    avatar_url: Option<String>,
    mentions: Vec<Uuid>,
    mentions_everyone: bool,
    mention_roles: Vec<Uuid>,
    pub forwarded: bool,
    pub sticker: Option<String>,
    pub pinned: bool,
    /// Bulunduğu yanıt dizisinin ilk mesajı.
    pub thread_root: Option<Uuid>,
    deleted: bool,

    pub reply_to: Option<Uuid>,
    reply_content: Option<String>,
    reply_sticker: Option<String>,
    /// Yanıtlanan mesaj silindiyse yazarı da boş gelir.
    reply_author_id: Option<Uuid>,
    reply_username: Option<String>,
    reply_display_name: Option<String>,
    reply_avatar_url: Option<String>,
}

/// Mesaj sorgusunu ortak SELECT kısmıyla derleme anında birleştirir
/// (`&'static str` olur; SQLx'in dinamik SQL korumasına takılmaz).
#[macro_export]
macro_rules! select_messages {
    ($rest:literal) => {
        concat!(
            "SELECT m.id, COALESCE(m.channel_id, m.conversation_id) AS channel_id, ch.server_id, m.author_id,
                    m.content, m.edited_at, m.created_at, m.mentions, m.mentions_everyone, m.mention_roles, m.forwarded, m.sticker,
                    m.pinned_at IS NOT NULL AS pinned, m.thread_root, m.deleted_at IS NOT NULL AS deleted, u.username, u.display_name, u.avatar_url,
                    m.reply_to, r.content AS reply_content, r.sticker AS reply_sticker, ru.id AS reply_author_id, ru.username AS reply_username,
                    ru.display_name AS reply_display_name, ru.avatar_url AS reply_avatar_url
             FROM messages m JOIN users u ON u.id = m.author_id
             LEFT JOIN channels ch ON ch.id = m.channel_id
             LEFT JOIN messages r ON r.id = m.reply_to AND r.deleted_at IS NULL
             LEFT JOIN users ru ON ru.id = r.author_id ",
            $rest
        )
    };
}

#[derive(sqlx::FromRow)]
pub struct AttachmentRow {
    pub id: Uuid,
    pub uploader_id: Uuid,
    pub message_id: Option<Uuid>,
    pub name: String,
    pub content_type: String,
    pub size: i64,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub voice_ms: Option<i32>,
    pub voice_wave: Option<String>,
}

impl AttachmentRow {
    pub fn into_api(self) -> Attachment {
        Attachment {
            id: self.id,
            name: self.name,
            content_type: self.content_type,
            size: self.size,
            width: self.width,
            height: self.height,
            voice: self.voice_ms.zip(self.voice_wave).map(|(ms, wave)| VoiceNote { ms, wave }),
        }
    }
}

/// Satırları dosyaları, tepkileri ve anılan kişileriyle birlikte API tipine çevirir.
pub async fn load(db: &PgPool, rows: Vec<MessageRow>) -> sqlx::Result<Vec<Message>> {
    if rows.is_empty() {
        return Ok(vec![]);
    }
    // Yanıtlanan mesajların dosyaları da özet ("📷 Fotoğraf") için gerekir.
    let ids: Vec<Uuid> = rows.iter().flat_map(|r| [Some(r.id), r.reply_to]).flatten().collect();

    let mut files: HashMap<Uuid, Vec<Attachment>> = HashMap::new();
    let list: Vec<AttachmentRow> =
        sqlx::query_as("SELECT * FROM attachments WHERE message_id = ANY($1) ORDER BY position")
            .bind(&ids)
            .fetch_all(db)
            .await?;
    for a in list {
        if let Some(id) = a.message_id {
            files.entry(id).or_default().push(a.into_api());
        }
    }
    let mut reactions = reactions(db, &ids).await?;

    let people: Vec<Uuid> = rows.iter().flat_map(|r| r.mentions.iter().copied()).collect();
    let people: HashMap<Uuid, MessageAuthor> =
        sqlx::query_as::<_, (Uuid, String, Option<String>, Option<String>)>(
            "SELECT id, username, display_name, avatar_url FROM users WHERE id = ANY($1)",
        )
        .bind(&people)
        .fetch_all(db)
        .await?
        .into_iter()
        .map(|(id, username, display_name, avatar_url)| (id, MessageAuthor { id, username, display_name, avatar_url }))
        .collect();

    let role_ids: Vec<Uuid> = rows.iter().flat_map(|r| r.mention_roles.iter().copied()).collect();
    let mut roles: HashMap<Uuid, RoleMention> = HashMap::new();
    if !role_ids.is_empty() {
        let list: Vec<(Uuid, String, Option<String>, Vec<Uuid>)> = sqlx::query_as(
            "SELECT r.id, r.name, r.color, ARRAY(SELECT user_id FROM member_roles m WHERE m.role_id = r.id)
             FROM roles r WHERE r.id = ANY($1)",
        )
        .bind(&role_ids)
        .fetch_all(db)
        .await?;
        roles.extend(list.into_iter().map(|(id, name, color, members)| (id, RoleMention { id, name, color, members })));
    }

    let mut threads = threads(db, &ids).await?;
    let mut polls = polls(db, &ids).await?;
    let mut previews: HashMap<Uuid, Vec<LinkPreview>> = HashMap::new();
    let list: Vec<(Uuid, String, String, Option<String>, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT message_id, url, title, description, site_name, image_url FROM link_previews
         WHERE message_id = ANY($1) ORDER BY message_id, position",
    )
    .bind(&ids)
    .fetch_all(db)
    .await?;
    for (id, url, title, description, site_name, image_url) in list {
        previews.entry(id).or_default().push(LinkPreview { url, title, description, site_name, image_url });
    }

    Ok(rows
        .into_iter()
        .map(|r| {
            let reply = r.reply_to.map(|id| {
                let author = r.reply_author_id.zip(r.reply_username).map(|(id, username)| MessageAuthor {
                    id,
                    username,
                    display_name: r.reply_display_name,
                    avatar_url: r.reply_avatar_url,
                });
                let mut summary = markdown::plain(r.reply_content.as_deref().unwrap_or_default(), REPLY_SUMMARY_MAX);
                if let (true, Some(s)) = (summary.is_empty(), r.reply_sticker.as_deref().and_then(shared::Sticker::find)) {
                    summary = s.label();
                }
                if let (true, Some(a)) = (summary.is_empty(), files.get(&id).and_then(|l| l.first())) {
                    summary = a.label();
                }
                Reply { id, author, summary }
            });
            Message {
                id: r.id,
                channel_id: r.channel_id,
                server_id: r.server_id,
                author: MessageAuthor {
                    id: r.author_id,
                    username: r.username,
                    display_name: r.display_name,
                    avatar_url: r.avatar_url,
                },
                content: r.content,
                reply,
                mentions: r.mentions.iter().filter_map(|id| people.get(id).cloned()).collect(),
                mentions_everyone: r.mentions_everyone,
                mention_roles: r.mention_roles.iter().filter_map(|id| roles.get(id).cloned()).collect(),
                attachments: files.get(&r.id).cloned().unwrap_or_default(),
                reactions: reactions.remove(&r.id).unwrap_or_default(),
                pinned: r.pinned,
                forwarded: r.forwarded,
                poll: polls.remove(&r.id),
                previews: previews.remove(&r.id).unwrap_or_default(),
                sticker: r.sticker,
                thread_id: r.thread_root,
                thread: threads.remove(&r.id),
                deleted: r.deleted,
                edited_at: r.edited_at,
                created_at: r.created_at,
            }
        })
        .collect())
}

/// Silinmemiş mesajı getirir.
pub async fn find_row(db: &PgPool, id: Uuid) -> sqlx::Result<Option<MessageRow>> {
    sqlx::query_as(select_messages!("WHERE m.id = $1 AND m.deleted_at IS NULL")).bind(id).fetch_optional(db).await
}

/// Mesajı getirir; silinmişse sadece altında yanıt dizisi varsa.
pub async fn find_row_or_stub(db: &PgPool, id: Uuid) -> sqlx::Result<Option<MessageRow>> {
    sqlx::query_as(select_messages!(
        "WHERE m.id = $1 AND (m.deleted_at IS NULL OR EXISTS (
            SELECT 1 FROM messages t WHERE t.thread_root = m.id AND t.deleted_at IS NULL))"
    ))
    .bind(id)
    .fetch_optional(db)
    .await
}

/// Bu mesajların altındaki yanıt dizilerinin özeti.
pub async fn threads(db: &PgPool, messages: &[Uuid]) -> sqlx::Result<HashMap<Uuid, ThreadSummary>> {
    let rows: Vec<(Uuid, i64, Uuid, DateTime<Utc>)> = sqlx::query_as(
        "SELECT thread_root, count(*), (array_agg(id ORDER BY id DESC))[1], max(created_at)
         FROM messages WHERE thread_root = ANY($1) AND deleted_at IS NULL GROUP BY thread_root",
    )
    .bind(messages)
    .fetch_all(db)
    .await?;
    let mut map: HashMap<Uuid, ThreadSummary> =
        rows.into_iter().map(|(root, count, last_id, last_at)| (root, ThreadSummary { count, last_id, last_at, people: vec![] })).collect();
    if map.is_empty() {
        return Ok(map);
    }
    let people: Vec<(Uuid, Uuid, String, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT m.thread_root, u.id, u.username, u.display_name, u.avatar_url
         FROM messages m JOIN users u ON u.id = m.author_id
         WHERE m.thread_root = ANY($1) AND m.deleted_at IS NULL
         GROUP BY m.thread_root, u.id ORDER BY max(m.created_at) DESC",
    )
    .bind(messages)
    .fetch_all(db)
    .await?;
    for (root, id, username, display_name, avatar_url) in people {
        if let Some(t) = map.get_mut(&root).filter(|t| t.people.len() < THREAD_PEOPLE) {
            t.people.push(MessageAuthor { id, username, display_name, avatar_url });
        }
    }
    Ok(map)
}

pub async fn polls(db: &PgPool, messages: &[Uuid]) -> sqlx::Result<HashMap<Uuid, Poll>> {
    let rows: Vec<(Uuid, bool, Option<DateTime<Utc>>)> =
        sqlx::query_as("SELECT message_id, multiple, closes_at FROM polls WHERE message_id = ANY($1)").bind(messages).fetch_all(db).await?;
    let mut map: HashMap<Uuid, Poll> =
        rows.into_iter().map(|(id, multiple, closes_at)| (id, Poll { options: vec![], multiple, closes_at })).collect();
    if map.is_empty() {
        return Ok(map);
    }
    let options: Vec<(Uuid, String, Vec<Uuid>)> = sqlx::query_as(
        "SELECT o.message_id, o.text, ARRAY(
            SELECT v.user_id FROM poll_votes v WHERE v.message_id = o.message_id AND v.position = o.position ORDER BY v.created_at)
         FROM poll_options o WHERE o.message_id = ANY($1) ORDER BY o.message_id, o.position",
    )
    .bind(messages)
    .fetch_all(db)
    .await?;
    for (id, text, votes) in options {
        if let Some(p) = map.get_mut(&id) {
            p.options.push(PollOption { text, votes });
        }
    }
    Ok(map)
}

/// Mesajların tepkileri: ilk verilen emoji önce.
pub async fn reactions(db: &PgPool, messages: &[Uuid]) -> sqlx::Result<HashMap<Uuid, Vec<Reaction>>> {
    let rows: Vec<(Uuid, String, Vec<Uuid>)> = sqlx::query_as(
        "SELECT message_id, emoji, array_agg(user_id ORDER BY created_at, user_id)
         FROM reactions WHERE message_id = ANY($1)
         GROUP BY message_id, emoji ORDER BY min(created_at), emoji",
    )
    .bind(messages)
    .fetch_all(db)
    .await?;
    let mut map: HashMap<Uuid, Vec<Reaction>> = HashMap::new();
    for (id, emoji, users) in rows {
        map.entry(id).or_default().push(Reaction { emoji, users });
    }
    Ok(map)
}

/// Kullanıcının kanal ve sohbetlerindeki okunmamış mesajlar; takip ettiği diziler ayrı kayıttır. Kanalda,
/// katılmadan önce yazılanlar sayılmaz. `visible`: görebildiği kanallar.
pub async fn unread(db: &PgPool, user: Uuid, visible: &[Uuid]) -> sqlx::Result<Vec<Unread>> {
    let rows: Vec<(Uuid, Option<Uuid>, i64, i64, Vec<Uuid>)> = sqlx::query_as(
        "SELECT place_id, server_id, count(*), count(*) FILTER (WHERE mentioned), array_agg(id ORDER BY id)
         FROM (
            SELECT c.id AS place_id, c.server_id, m.id, (m.mentions_everyone OR $1 = ANY(m.mentions) OR m.mention_roles && ARRAY(
                        SELECT role_id FROM member_roles r WHERE r.server_id = sm.server_id AND r.user_id = $1)) AS mentioned
            FROM server_members sm
            JOIN channels c ON c.server_id = sm.server_id AND c.id = ANY($2)
            LEFT JOIN read_states rs ON rs.user_id = $1 AND rs.place_id = c.id
            JOIN messages m ON m.channel_id = c.id AND m.created_at >= sm.joined_at
             AND (rs.last_read_id IS NULL OR m.id > rs.last_read_id)
            WHERE sm.user_id = $1 AND m.author_id <> $1 AND m.deleted_at IS NULL AND m.thread_root IS NULL
            UNION ALL
            SELECT cm.conversation_id, NULL, m.id, (m.mentions_everyone OR $1 = ANY(m.mentions))
            FROM conversation_members cm
            LEFT JOIN read_states rs ON rs.user_id = $1 AND rs.place_id = cm.conversation_id
            JOIN messages m ON m.conversation_id = cm.conversation_id AND m.created_at >= cm.joined_at
             AND (rs.last_read_id IS NULL OR m.id > rs.last_read_id)
            WHERE cm.user_id = $1 AND m.author_id <> $1 AND m.deleted_at IS NULL AND m.thread_root IS NULL
         ) x GROUP BY place_id, server_id",
    )
    .bind(user)
    .bind(visible)
    .fetch_all(db)
    .await?;
    let mut list: Vec<Unread> = rows
        .into_iter()
        .filter_map(|(channel_id, server_id, count, mentions, ids)| {
            Some(Unread { channel_id, thread: None, server_id, count, mentions, first_id: *ids.first()?, last_id: *ids.last()? })
        })
        .collect();
    list.extend(unread_threads(db, user, visible).await?);
    Ok(list)
}

/// Takip ettiği dizilerdeki okunmamış yanıtlar. Takip etmediği dizide sadece anıldıkları sayılır.
async fn unread_threads(db: &PgPool, user: Uuid, visible: &[Uuid]) -> sqlx::Result<Vec<Unread>> {
    let rows: Vec<(Uuid, Uuid, Option<Uuid>, i64, i64, Vec<Uuid>)> = sqlx::query_as(
        "WITH replies AS MATERIALIZED (
            SELECT m.id, m.thread_root, COALESCE(m.channel_id, m.conversation_id) AS place_id, c.server_id,
                   (m.mentions_everyone OR $1 = ANY(m.mentions) OR m.mention_roles && ARRAY(
                        SELECT role_id FROM member_roles r WHERE r.server_id = sm.server_id AND r.user_id = $1)) AS mentioned
            FROM messages m
            LEFT JOIN channels c ON c.id = m.channel_id AND c.id = ANY($2)
            LEFT JOIN server_members sm ON sm.server_id = c.server_id AND sm.user_id = $1
            LEFT JOIN conversation_members cm ON cm.conversation_id = m.conversation_id AND cm.user_id = $1
            LEFT JOIN read_states rs ON rs.user_id = $1 AND rs.place_id = m.thread_root
            WHERE m.thread_root IS NOT NULL AND m.author_id <> $1 AND m.deleted_at IS NULL
              AND m.created_at >= COALESCE(sm.joined_at, cm.joined_at)
              AND (rs.last_read_id IS NULL OR m.id > rs.last_read_id)
         ), followed AS MATERIALIZED (
            SELECT root FROM (SELECT DISTINCT thread_root AS root FROM replies) r WHERE thread_followed(root, $1)
         )
         SELECT thread_root, place_id, server_id, count(*), count(*) FILTER (WHERE mentioned), array_agg(id ORDER BY id)
         FROM replies WHERE mentioned OR thread_root IN (SELECT root FROM followed)
         GROUP BY thread_root, place_id, server_id",
    )
    .bind(user)
    .bind(visible)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|(root, channel_id, server_id, count, mentions, ids)| {
            Some(Unread { channel_id, thread: Some(root), server_id, count, mentions, first_id: *ids.first()?, last_id: *ids.last()? })
        })
        .collect())
}

/// Bu kişilerden diziyi takip edenler.
pub async fn thread_followers(db: &PgPool, root: Uuid, people: &[Uuid]) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar("SELECT p FROM unnest($2::uuid[]) p WHERE thread_followed($1, p)").bind(root).bind(people).fetch_all(db).await
}

/// Okunma durumunu ileri alır; geri gitmez.
pub async fn mark_read(db: &PgPool, user: Uuid, place: Uuid, message: Uuid) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO read_states (user_id, place_id, last_read_id) VALUES ($1, $2, $3)
         ON CONFLICT (user_id, place_id)
         DO UPDATE SET last_read_id = GREATEST(read_states.last_read_id, EXCLUDED.last_read_id)",
    )
    .bind(user)
    .bind(place)
    .bind(message)
    .execute(db)
    .await?;
    Ok(())
}
