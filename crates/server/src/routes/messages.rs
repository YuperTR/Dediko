//! Kanal ve sohbet (DM) mesajları.

use shared::t;
use shared::ts;
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use shared::{
    AROUND_PAGE, ATTACHMENTS_PER_MESSAGE, AuditAction, Channel, ChannelKind, ConversationKind, CreatePoll, EditMessage, MESSAGE_PAGE, POLL_OPTION_MAX,
    POLL_OPTIONS, POLL_QUESTION_MAX, MarkRead, Message, MessageQuery, Perm, ReadReceipt,
    REACTIONS_PER_MESSAGE, Reaction, SendMessage, ServerEvent, ThreadState, TypingQuery, Unread, clean_message, is_reaction_emoji, markdown, role_handle,
};
use uuid::Uuid;

use crate::{
    AppState,
    auth::AuthUser,
    db::{
        access::{self, Access},
        messages::{self, MessageRow},
        servers,
        social,
        users::UserRow,
    },
    error::{AppError, AppResult},
    previews, select_messages, uploads,
};

/// Mesajların yazıldığı yer. Uç noktalardaki `{id}` ikisinden biri olabilir.
pub enum Place {
    /// Kanal ve isteği yapanın sunucudaki yetkileri.
    Channel(Channel, Access),
    /// Sohbetin id'si, üyeleri (kendisi dahil) ve grup olup olmadığı.
    Conversation(Uuid, Vec<Uuid>, bool),
}

impl Place {
    pub fn id(&self) -> Uuid {
        match self {
            Place::Channel(c, _) => c.id,
            Place::Conversation(id, ..) => *id,
        }
    }

    /// Buradaki mesajları gören herkese gönderir.
    pub async fn broadcast(&self, state: &AppState, event: &ServerEvent) {
        state.hub.send_to(&self.viewers(state).await, event);
    }

    pub async fn broadcast_except(&self, state: &AppState, user: Uuid, event: &ServerEvent) {
        let ids: Vec<Uuid> = self.viewers(state).await.into_iter().filter(|id| *id != user).collect();
        state.hub.send_to(&ids, event);
    }

    async fn viewers(&self, state: &AppState) -> Vec<Uuid> {
        match self {
            Place::Channel(channel, access) => access::viewers(&state.db, &access.server, channel).await.unwrap_or_else(|e| {
                tracing::error!("kanalı görenler alınamadı: {e}");
                vec![]
            }),
            Place::Conversation(_, members, _) => members.clone(),
        }
    }
}

/// Kanalı (kullanıcı görebiliyorsa) ya da sohbeti (üyesiyse) getirir.
pub async fn place_for_user(state: &AppState, id: Uuid, user_id: Uuid) -> AppResult<Place> {
    let not_found = || AppError::not_found(ts!("Kanal bulunamadı.", "Channel not found."));
    if let Some(channel) = servers::channel(&state.db, id).await? {
        let access = Access::load(&state.db, channel.server_id, user_id).await.map_err(|_| not_found())?;
        if !access.in_channel(&channel).has(Perm::ViewChannels) {
            return Err(not_found());
        }
        return Ok(Place::Channel(channel, access));
    }
    let members = social::conversation_member_ids(&state.db, id).await?;
    if !members.contains(&user_id) {
        return Err(not_found());
    }
    let group = matches!(social::conversation_info(&state.db, id).await?, Some((ConversationKind::GroupDm, _)));
    Ok(Place::Conversation(id, members, group))
}

/// Kullanıcı buraya yazabilir mi?
pub async fn check_can_write(state: &AppState, place: &Place) -> AppResult<()> {
    match place {
        Place::Channel(channel, access) => {
            if channel.kind == ChannelKind::Voice {
                return Err(AppError::bad_request("voice_channel", ts!("Sesli kanallara mesaj yazılamaz.", "You can't write messages in voice channels.")));
            }
            check_not_silenced(access)?;
            if !shared::can_write(access.in_channel(channel), channel.kind) {
                return Err(AppError::forbidden(match channel.kind {
                    ChannelKind::Announcement => ts!("Duyuru kanalına sadece yetkililer yazabilir.", "Only authorized members can write in announcement channels."),
                    _ => ts!("Bu kanala yazma iznin yok.", "You don't have permission to write in this channel."),
                }));
            }
            Ok(())
        }
        Place::Conversation(..) => check_not_blocked(state, place).await,
    }
}

pub fn check_not_silenced(access: &Access) -> AppResult<()> {
    if access.standing.is_silenced(chrono::Utc::now()) && !access.can(Perm::Administrator) {
        return Err(AppError::forbidden(ts!("Bu sunucuda susturuldun; mesaj yazamaz ve tepki veremezsin.", "You are muted on this server; you can't write or react.")));
    }
    Ok(())
}

/// Kanalda verilen izin var mı? DM'lerde kısıtlama yoktur.
pub fn check_perm(place: &Place, perm: Perm, message: &str) -> AppResult<()> {
    match place {
        Place::Channel(channel, access) if !access.in_channel(channel).has(perm) => Err(AppError::forbidden(message)),
        _ => Ok(()),
    }
}

/// Birebir sohbette iki taraftan biri engellediyse yazılamaz, tepki verilemez.
pub async fn check_not_blocked(state: &AppState, place: &Place) -> AppResult<()> {
    if let Place::Conversation(_, members, false) = place {
        if let [a, b] = members[..] {
            let deleted: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users WHERE id IN ($1, $2) AND deleted_at IS NOT NULL)")
                .bind(a)
                .bind(b)
                .fetch_one(&state.db)
                .await?;
            if deleted {
                return Err(AppError::forbidden(ts!("Bu hesap silinmiş.", "This account has been deleted.")));
            }
            if social::blocked_between(&state.db, a, b).await? {
                return Err(AppError::forbidden(ts!("Bu kişiye mesaj gönderemezsin.", "You can't message this person.")));
            }
        }
    }
    Ok(())
}

/// Mesajı ve bulunduğu yeri getirir. Göremeyen kişi için de 404.
pub async fn message_for_user(state: &AppState, id: Uuid, user_id: Uuid) -> AppResult<(MessageRow, Place)> {
    let not_found = || AppError::not_found(ts!("Mesaj bulunamadı.", "Message not found."));
    let row = messages::find_row(&state.db, id).await?.ok_or_else(not_found)?;
    let place = place_for_user(state, row.channel_id, user_id).await.map_err(|_| not_found())?;
    Ok((row, place))
}

pub async fn load_one(state: &AppState, id: Uuid) -> AppResult<Message> {
    let row = messages::find_row(&state.db, id).await?.ok_or_else(|| AppError::not_found(ts!("Mesaj bulunamadı.", "Message not found.")))?;
    messages::load(&state.db, vec![row]).await?.pop().ok_or_else(|| AppError::internal("mesaj yüklenemedi"))
}

/// Metinde anılanlar. Aynı ad hem kişinin hem rolünse kişi anılır.
struct Mentions {
    users: Vec<Uuid>,
    roles: Vec<Uuid>,
    everyone: bool,
}

/// Burada olmayan kişi ve rollerin adı düz metin kalır; izni olmayanın @herkes ve @rol yazması da.
async fn resolve_mentions(state: &AppState, place: &Place, content: &str) -> AppResult<Mentions> {
    let (mut names, mut everyone) = markdown::mentions(content);
    let may_mention_all = check_perm(place, Perm::MentionEveryone, "").is_ok();
    everyone &= may_mention_all;
    if names.is_empty() {
        return Ok(Mentions { users: vec![], roles: vec![], everyone });
    }
    let query = match place {
        Place::Channel(..) => {
            "SELECT u.id, lower(u.username) FROM users u JOIN server_members x ON x.user_id = u.id
             WHERE x.server_id = $1 AND lower(u.username) = ANY($2)"
        }
        Place::Conversation(..) => {
            "SELECT u.id, lower(u.username) FROM users u JOIN conversation_members x ON x.user_id = u.id
             WHERE x.conversation_id = $1 AND lower(u.username) = ANY($2)"
        }
    };
    let scope = match place {
        Place::Channel(_, access) => access.server.id,
        Place::Conversation(id, ..) => *id,
    };
    let found: Vec<(Uuid, String)> = sqlx::query_as(query).bind(scope).bind(&names).fetch_all(&state.db).await?;
    names.retain(|n| !found.iter().any(|(_, username)| username == n));
    let roles = match place {
        Place::Channel(_, access) if may_mention_all => {
            let handles: Vec<String> = names.iter().map(|n| role_handle(n)).collect();
            access.roles.iter().filter(|r| !r.is_default() && handles.contains(&r.handle())).map(|r| r.id).collect()
        }
        _ => vec![],
    };
    Ok(Mentions { users: found.into_iter().map(|(id, _)| id).collect(), roles, everyone })
}

/// Dizinin ilk mesajı burada mı? Dizinin içindeki mesajdan yeni dizi başlatılamaz.
async fn check_thread(state: &AppState, place: Uuid, root: Uuid) -> AppResult<()> {
    match messages::find_row_or_stub(&state.db, root).await? {
        Some(r) if r.channel_id == place && r.thread_root.is_none() => Ok(()),
        _ => Err(AppError::not_found(ts!("Bu yanıt dizisi bulunamadı; ilk mesajı silinmiş olabilir.", "Thread not found; its first message may have been deleted."))),
    }
}

/// Dizide yanıt eklenince ya da silinince özetini kanala bildirir.
async fn broadcast_thread(state: &AppState, place: &Place, root: Uuid) -> AppResult<()> {
    let thread = messages::threads(&state.db, &[root]).await?.remove(&root);
    let channel_id = place.id();
    // Silinmiş ilk mesajın yeri, son yanıtla birlikte kalkar.
    let gone = thread.is_none() && messages::find_row(&state.db, root).await?.is_none();
    let event = if gone {
        ServerEvent::MessageDeleted { channel_id, message_id: root }
    } else {
        ServerEvent::ThreadUpdated { channel_id, message_id: root, thread }
    };
    place.broadcast(state, &event).await;
    Ok(())
}

/// `GET /api/channels/{id}/messages`: en yeniden eskiye sayfa; dönen liste eskiden yeniye sıralı.
pub async fn list(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(channel_id): Path<Uuid>,
    Query(q): Query<MessageQuery>,
) -> AppResult<Json<Vec<Message>>> {
    let place = place_for_user(&state, channel_id, auth.user.id).await?;
    if let Some(root) = q.thread {
        check_thread(&state, channel_id, root).await?;
    }
    let is_dm = matches!(place, Place::Conversation(..));
    let older = async |before: Option<Uuid>, limit: i64| -> sqlx::Result<Vec<MessageRow>> {
        let mut rows: Vec<MessageRow> = sqlx::query_as(select_messages!(
            "WHERE ((m.channel_id = $1 AND NOT $4) OR (m.conversation_id = $1 AND $4))
               AND CASE WHEN $5::uuid IS NULL THEN m.thread_root IS NULL ELSE m.thread_root = $5 OR m.id = $5 END
               AND (m.deleted_at IS NULL OR EXISTS (SELECT 1 FROM messages t WHERE t.thread_root = m.id AND t.deleted_at IS NULL))
               AND ($2::uuid IS NULL OR m.id < $2)
             ORDER BY m.id DESC LIMIT $3"
        ))
        .bind(channel_id)
        .bind(before)
        .bind(limit)
        .bind(is_dm)
        .bind(q.thread)
        .fetch_all(&state.db)
        .await?;
        rows.reverse();
        Ok(rows)
    };
    // `inclusive`: verilen mesajın kendisi de gelsin.
    let newer = async |from: Uuid, inclusive: bool, limit: i64| -> sqlx::Result<Vec<MessageRow>> {
        sqlx::query_as(select_messages!(
            "WHERE ((m.channel_id = $1 AND NOT $4) OR (m.conversation_id = $1 AND $4))
               AND CASE WHEN $6::uuid IS NULL THEN m.thread_root IS NULL ELSE m.thread_root = $6 OR m.id = $6 END
               AND (m.deleted_at IS NULL OR EXISTS (SELECT 1 FROM messages t WHERE t.thread_root = m.id AND t.deleted_at IS NULL))
               AND (m.id > $2 OR (m.id = $2 AND $5))
             ORDER BY m.id LIMIT $3"
        ))
        .bind(channel_id)
        .bind(from)
        .bind(limit)
        .bind(is_dm)
        .bind(inclusive)
        .bind(q.thread)
        .fetch_all(&state.db)
        .await
    };
    let limit = q.limit.unwrap_or(MESSAGE_PAGE).clamp(1, 100);
    let rows = match (q.around, q.after) {
        (Some(id), _) => {
            let mut rows = older(Some(id), AROUND_PAGE).await?;
            rows.extend(newer(id, true, AROUND_PAGE + 1).await?);
            rows
        }
        (None, Some(id)) => newer(id, false, limit).await?,
        _ => older(q.before, limit).await?,
    };
    Ok(Json(messages::load(&state.db, rows).await?))
}

/// Kaydedilecek mesaj; metni temizlenmiş ve izinleri denetlenmiş olmalı.
#[derive(Default)]
pub struct NewMessage {
    pub content: String,
    pub nonce: Option<Uuid>,
    pub reply_to: Option<Uuid>,
    /// Yazıldığı dizinin ilk mesajı.
    pub thread: Option<Uuid>,
    /// Yazarın yüklediği, henüz gönderilmemiş dosyalar.
    pub attachments: Vec<Uuid>,
    pub mentions: Vec<Uuid>,
    pub mention_roles: Vec<Uuid>,
    pub mentions_everyone: bool,
    pub forwarded: bool,
    pub poll: Option<CreatePoll>,
    pub sticker: Option<String>,
}

/// Mesajı kaydeder, görenlere gönderir ve bağlantı önizlemelerini arka planda başlatır.
pub async fn create_message(state: &AppState, me: Uuid, place: &Place, new: NewMessage) -> AppResult<Message> {
    let place_id = place.id();
    // Birebir sohbetin ilk mesajı mı? Öyleyse karşı tarafın listesine de eklenecek.
    let (channel, conversation, first_in_conversation) = match place {
        Place::Channel(..) => (Some(place_id), None, false),
        Place::Conversation(id, ..) => {
            let any: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM messages WHERE conversation_id = $1)")
                .bind(id)
                .fetch_one(&state.db)
                .await?;
            (None, Some(*id), !any)
        }
    };

    let mentioned = new.mentions.len() + new.mention_roles.len() + new.mentions_everyone as usize;
    super::audit::check(state, place, me, &new.content, mentioned).await?;

    let id = Uuid::now_v7();
    let mut tx = state.db.begin().await?;
    sqlx::query(
        "INSERT INTO messages (id, channel_id, conversation_id, author_id, content, nonce, reply_to, mentions, mentions_everyone,
                               mention_roles, forwarded, thread_root, sticker)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
    )
    .bind(id)
    .bind(channel)
    .bind(conversation)
    .bind(me)
    .bind(&new.content)
    .bind(new.nonce)
    .bind(new.reply_to)
    .bind(&new.mentions)
    .bind(new.mentions_everyone)
    .bind(&new.mention_roles)
    .bind(new.forwarded)
    .bind(new.thread)
    .bind(&new.sticker)
    .execute(&mut *tx)
    .await?;
    if !new.attachments.is_empty() {
        // Sadece kendi yüklediği ve henüz kullanılmamış dosyalar.
        let claimed = sqlx::query(
            "UPDATE attachments SET message_id = $1, position = array_position($2, id)
             WHERE id = ANY($2) AND uploader_id = $3 AND message_id IS NULL",
        )
        .bind(id)
        .bind(&new.attachments)
        .bind(me)
        .execute(&mut *tx)
        .await?;
        if claimed.rows_affected() != new.attachments.len() as u64 {
            return Err(AppError::bad_request("file_not_found", ts!("Dosya bulunamadı. Yeniden yüklemeyi dene.", "File not found. Try uploading it again.")));
        }
    }
    if let Some(poll) = &new.poll {
        sqlx::query("INSERT INTO polls (message_id, multiple, closes_at) VALUES ($1, $2, $3)")
            .bind(id)
            .bind(poll.multiple)
            .bind(poll.hours.map(|h| chrono::Utc::now() + chrono::Duration::hours(h)))
            .execute(&mut *tx)
            .await?;
        sqlx::query("INSERT INTO poll_options (message_id, position, text) SELECT $1, (i - 1)::int, t FROM unnest($2::text[]) WITH ORDINALITY x(t, i)")
            .bind(id)
            .bind(&poll.options)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    // Yazan kişi, yazdığı yeri okumuş demektir.
    messages::mark_read(&state.db, me, new.thread.unwrap_or(place_id), id).await?;
    let message = load_one(state, id).await?;

    if let (true, Place::Conversation(id, members, _)) = (first_in_conversation, place) {
        send_conversation(state, *id, members).await?;
    }
    place.broadcast(state, &ServerEvent::MessageCreated(message.clone())).await;
    if let Some(root) = new.thread {
        broadcast_thread(state, place, root).await?;
        let mut people = place.viewers(state).await;
        people.retain(|id| *id != me);
        let followers = messages::thread_followers(&state.db, root, &people).await?;
        people.retain(|id| followers.contains(id) || message.mentions(*id));
        state.hub.send_to(&people, &ServerEvent::ThreadActivity(message.clone()));
    }
    if message.poll.is_none() {
        previews::fetch_in_background(state, &message);
    }
    Ok(message)
}

/// Anketi denetler, seçeneklerdeki boşlukları temizler.
fn clean_poll(question: &str, poll: CreatePoll) -> AppResult<CreatePoll> {
    let bad = |m: &str| Err(AppError::bad_request("invalid_poll", m));
    if question.chars().count() > POLL_QUESTION_MAX {
        return bad(ts!("Anket sorusu en fazla 300 karakter olabilir.", "A poll question can be at most 300 characters."));
    }
    let options: Vec<String> = poll.options.iter().map(|o| o.trim().to_string()).filter(|o| !o.is_empty()).collect();
    if !POLL_OPTIONS.contains(&options.len()) {
        return bad(ts!("Ankette 2-10 seçenek olmalı.", "A poll needs 2-10 options."));
    }
    if options.iter().any(|o| o.chars().count() > POLL_OPTION_MAX) {
        return bad(ts!("Seçenekler en fazla 100 karakter olabilir.", "Options can be at most 100 characters."));
    }
    if poll.hours.is_some_and(|h| !(1..=24 * 30).contains(&h)) {
        return bad(ts!("Anket süresi 1 saat ile 30 gün arasında olmalı.", "Poll duration must be between 1 hour and 30 days."));
    }
    Ok(CreatePoll { options, ..poll })
}

/// `POST /api/channels/{id}/messages`
pub async fn send(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(channel_id): Path<Uuid>,
    Json(req): Json<SendMessage>,
) -> AppResult<(StatusCode, Json<Message>)> {
    let me = auth.user.id;
    let place = place_for_user(&state, channel_id, me).await?;
    check_can_write(&state, &place).await?;
    if !req.attachments.is_empty() {
        check_perm(&place, Perm::AttachFiles, ts!("Bu kanala dosya gönderme iznin yok.", "You don't have permission to send files in this channel."))?;
    }
    let content = clean_message(&req.content, !req.attachments.is_empty() || req.sticker.is_some()).map_err(|m| AppError::bad_request("invalid_message", m))?;
    if req.attachments.len() > ATTACHMENTS_PER_MESSAGE {
        return Err(AppError::bad_request("too_many_files", t!("Bir mesaja en fazla {ATTACHMENTS_PER_MESSAGE} dosya eklenebilir.", "A message can have at most {ATTACHMENTS_PER_MESSAGE} files.")));
    }
    let poll = req.poll.map(|p| clean_poll(&content, p)).transpose()?;
    if poll.is_some() && (content.is_empty() || !req.attachments.is_empty()) {
        return Err(AppError::bad_request("invalid_poll", ts!("Anketin bir sorusu olmalı ve dosya eklenemez.", "A poll needs a question and can't have files.")));
    }
    if let Some(sticker) = &req.sticker {
        if shared::Sticker::find(sticker).is_none() {
            return Err(AppError::bad_request("invalid_sticker", ts!("Böyle bir çıkartma yok.", "There's no such sticker.")));
        }
        if !content.is_empty() || !req.attachments.is_empty() || poll.is_some() {
            return Err(AppError::bad_request("invalid_sticker", ts!("Çıkartma tek başına gönderilir.", "A sticker is sent on its own.")));
        }
    }

    // Aynı nonce ile daha önce kaydedilmişse onu döndür (tekrar deneme).
    if let Some(nonce) = req.nonce {
        let existing: Option<Uuid> = sqlx::query_scalar("SELECT id FROM messages WHERE author_id = $1 AND nonce = $2")
            .bind(me)
            .bind(nonce)
            .fetch_optional(&state.db)
            .await?;
        if let Some(id) = existing {
            return Ok((StatusCode::OK, Json(load_one(&state, id).await?)));
        }
    }

    let Mentions { users: mut mentions, roles: mention_roles, everyone } = resolve_mentions(&state, &place, &content).await?;
    if let Some(root) = req.thread {
        check_thread(&state, channel_id, root).await?;
    }
    if let Some(reply_to) = req.reply_to {
        let target = messages::find_row(&state.db, reply_to)
            .await?
            .filter(|r| r.channel_id == channel_id && (r.thread_root == req.thread || Some(r.id) == req.thread))
            .ok_or_else(|| AppError::bad_request("reply_not_found", ts!("Yanıtladığın mesaj silinmiş.", "The message you replied to was deleted.")))?;
        if target.author_id != me && !mentions.contains(&target.author_id) {
            mentions.push(target.author_id);
        }
    }
    let new = NewMessage {
        content,
        nonce: req.nonce,
        reply_to: req.reply_to,
        thread: req.thread,
        attachments: req.attachments,
        mentions,
        mention_roles,
        mentions_everyone: everyone,
        forwarded: false,
        poll,
        sticker: req.sticker,
    };
    Ok((StatusCode::CREATED, Json(create_message(&state, me, &place, new).await?)))
}

/// Sohbetin son halini her üyeye kendi gözünden gönderir.
pub async fn send_conversation(state: &AppState, id: Uuid, members: &[Uuid]) -> AppResult<()> {
    for &member in members {
        if let Some(c) = social::conversations(&state.db, &state.hub, member, Some(id)).await?.pop() {
            state.hub.send_to_user(member, &ServerEvent::ConversationUpdated(c));
        }
    }
    Ok(())
}

/// `PATCH /api/messages/{id}`: sadece yazarı düzenleyebilir.
pub async fn edit(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<EditMessage>,
) -> AppResult<Json<Message>> {
    let (row, place) = message_for_user(&state, id, auth.user.id).await?;
    if row.author_id != auth.user.id {
        return Err(AppError::forbidden(ts!("Sadece kendi mesajını düzenleyebilirsin.", "You can only edit your own messages.")));
    }
    let current = load_one(&state, id).await?;
    if current.sticker.is_some() {
        return Err(AppError::bad_request("sticker", ts!("Çıkartmalar düzenlenemez.", "Stickers can't be edited.")));
    }
    if current.poll.is_some() {
        return Err(AppError::bad_request("poll", ts!("Anketler düzenlenemez.", "Polls can't be edited.")));
    }
    check_can_write(&state, &place).await?;
    let has_files: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM attachments WHERE message_id = $1)")
        .bind(id)
        .fetch_one(&state.db)
        .await?;
    let content = clean_message(&req.content, has_files).map_err(|m| AppError::bad_request("invalid_message", m))?;
    if content == row.content {
        return Ok(Json(load_one(&state, id).await?));
    }
    let mentions = resolve_mentions(&state, &place, &content).await?;
    let mentioned = mentions.users.len() + mentions.roles.len() + mentions.everyone as usize;
    super::audit::check(&state, &place, auth.user.id, &content, mentioned).await?;
    // Yanıtlanan mesajın yazarı anılmış sayılmaya devam eder.
    sqlx::query(
        "UPDATE messages SET content = $2, mentions_everyone = $4, mention_roles = $5, edited_at = now(),
            mentions = ARRAY(
                SELECT DISTINCT x FROM unnest($3 || ARRAY(
                    SELECT r.author_id FROM messages r WHERE r.id = messages.reply_to AND r.author_id <> messages.author_id)) x)
         WHERE id = $1 AND deleted_at IS NULL",
    )
    .bind(id)
    .bind(&content)
    .bind(&mentions.users)
    .bind(mentions.everyone)
    .bind(&mentions.roles)
    .execute(&state.db)
    .await?;
    let message = load_one(&state, id).await?;
    place.broadcast(&state, &ServerEvent::MessageUpdated(message.clone())).await;
    if markdown::links(&message.content) != markdown::links(&row.content) {
        previews::fetch_in_background(&state, &message);
    }
    Ok(Json(message))
}

/// `DELETE /api/messages/{id}`: yazarı ya da mesajları yönetebilenler silebilir. İçerik ve
/// dosyalar gerçekten silinir; satır, yanıtlarda "silinmiş mesaj" diyebilmek için kalır.
pub async fn delete(State(state): State<AppState>, auth: AuthUser, Path(id): Path<Uuid>) -> AppResult<StatusCode> {
    let (row, place) = message_for_user(&state, id, auth.user.id).await?;
    let moderator = matches!(&place, Place::Channel(c, access) if access.in_channel(c).has(Perm::ManageMessages));
    if row.author_id != auth.user.id && !moderator {
        return Err(AppError::forbidden(ts!("Bu mesajı silemezsin.", "You can't delete this message.")));
    }
    let mut tx = state.db.begin().await?;
    sqlx::query("UPDATE messages SET deleted_at = now(), content = '', pinned_at = NULL, mentions = '{}', mention_roles = '{}', mentions_everyone = false WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM reactions WHERE message_id = $1").bind(id).execute(&mut *tx).await?;
    sqlx::query("DELETE FROM polls WHERE message_id = $1").bind(id).execute(&mut *tx).await?;
    sqlx::query("DELETE FROM bookmarks WHERE message_id = $1").bind(id).execute(&mut *tx).await?;
    let files: Vec<Uuid> = sqlx::query_scalar("DELETE FROM attachments WHERE message_id = $1 RETURNING id")
        .bind(id)
        .fetch_all(&mut *tx)
        .await?;
    tx.commit().await?;
    for file in files {
        uploads::remove_file(&state.config, file).await;
    }

    previews::clear(&state, id).await?;
    if let (Place::Channel(channel, _), true) = (&place, row.author_id != auth.user.id) {
        let target = format!("#{}", channel.name);
        super::audit::log(&state, channel.server_id, Some(auth.user.id), AuditAction::MessageDeleted, Some(&target), Some(row.author_id), None).await;
    }
    let channel_id = place.id();
    match messages::find_row_or_stub(&state.db, id).await? {
        // Altında yanıt dizisi var: yeri "silinmiş mesaj" olarak durur.
        Some(stub) => {
            for stub in messages::load(&state.db, vec![stub]).await? {
                place.broadcast(&state, &ServerEvent::MessageUpdated(stub)).await;
            }
        }
        None => place.broadcast(&state, &ServerEvent::MessageDeleted { channel_id, message_id: id }).await,
    }
    if let Some(root) = row.thread_root {
        broadcast_thread(&state, &place, root).await?;
    }
    // Sohbet listesinde bir önceki mesaj görünsün.
    if let Place::Conversation(id, members, _) = &place {
        send_conversation(&state, *id, members).await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

/// `PUT /api/messages/{id}/reactions/{emoji}`
pub async fn add_reaction(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, emoji)): Path<(Uuid, String)>,
) -> AppResult<Json<Vec<Reaction>>> {
    if !is_reaction_emoji(&emoji) {
        return Err(AppError::bad_request("invalid_emoji", ts!("Tepki olarak sadece emoji kullanılabilir.", "Only emoji can be used as reactions.")));
    }
    let (_, place) = message_for_user(&state, id, auth.user.id).await?;
    check_not_blocked(&state, &place).await?;
    if let Place::Channel(_, access) = &place {
        check_not_silenced(access)?;
    }
    check_perm(&place, Perm::AddReactions, ts!("Bu kanalda tepki verme iznin yok.", "You don't have permission to react in this channel."))?;
    let current = messages::reactions(&state.db, &[id]).await?.remove(&id).unwrap_or_default();
    if current.len() >= REACTIONS_PER_MESSAGE && !current.iter().any(|r| r.emoji == emoji) {
        return Err(AppError::bad_request("too_many_reactions", ts!("Bu mesaja daha fazla farklı tepki eklenemez.", "This message can't have more kinds of reactions.")));
    }
    sqlx::query("INSERT INTO reactions (message_id, emoji, user_id) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING")
        .bind(id)
        .bind(&emoji)
        .bind(auth.user.id)
        .execute(&state.db)
        .await?;
    broadcast_reactions(&state, &place, id).await
}

/// `DELETE /api/messages/{id}/reactions/{emoji}`: kendi tepkisini geri alır.
pub async fn remove_reaction(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, emoji)): Path<(Uuid, String)>,
) -> AppResult<Json<Vec<Reaction>>> {
    let (_, place) = message_for_user(&state, id, auth.user.id).await?;
    sqlx::query("DELETE FROM reactions WHERE message_id = $1 AND emoji = $2 AND user_id = $3")
        .bind(id)
        .bind(&emoji)
        .bind(auth.user.id)
        .execute(&state.db)
        .await?;
    broadcast_reactions(&state, &place, id).await
}

async fn broadcast_reactions(state: &AppState, place: &Place, id: Uuid) -> AppResult<Json<Vec<Reaction>>> {
    let reactions = messages::reactions(&state.db, &[id]).await?.remove(&id).unwrap_or_default();
    let event = ServerEvent::ReactionsUpdated { channel_id: place.id(), message_id: id, reactions: reactions.clone() };
    place.broadcast(state, &event).await;
    Ok(Json(reactions))
}

/// Dizinin ilk mesajı var ve kullanıcı görebiliyor mu?
pub async fn check_thread_visible(state: &AppState, root: Uuid, user: Uuid) -> AppResult<()> {
    let not_found = || AppError::not_found(ts!("Mesaj bulunamadı.", "Message not found."));
    let row = messages::find_row_or_stub(&state.db, root).await?.filter(|r| r.thread_root.is_none()).ok_or_else(not_found)?;
    place_for_user(state, row.channel_id, user).await.map_err(|_| not_found())?;
    Ok(())
}

/// `GET /api/threads/{id}`
pub async fn thread(State(state): State<AppState>, auth: AuthUser, Path(root): Path<Uuid>) -> AppResult<Json<ThreadState>> {
    check_thread_visible(&state, root, auth.user.id).await?;
    let following = !messages::thread_followers(&state.db, root, &[auth.user.id]).await?.is_empty();
    Ok(Json(ThreadState { following }))
}

/// `GET /api/unread`
pub async fn unread(State(state): State<AppState>, auth: AuthUser) -> AppResult<Json<Vec<Unread>>> {
    let visible = access::visible_channels(&state.db, auth.user.id).await?;
    Ok(Json(messages::unread(&state.db, auth.user.id, &visible).await?))
}

/// `PUT /api/channels/{id}/read`
pub async fn mark_read(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(channel_id): Path<Uuid>,
    Json(req): Json<MarkRead>,
) -> AppResult<StatusCode> {
    let place = place_for_user(&state, channel_id, auth.user.id).await?;
    // Var olmayan (ör. gelecekteki) bir id ile sonraki mesajlar okunmuş sayılmasın.
    let exists: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM messages WHERE id = $1 AND thread_root IS NOT DISTINCT FROM $3 AND COALESCE(channel_id, conversation_id) = $2)")
            .bind(req.message_id)
            .bind(channel_id)
            .bind(req.thread)
            .fetch_one(&state.db)
            .await?;
    if !exists {
        return Err(AppError::not_found(ts!("Mesaj bulunamadı.", "Message not found.")));
    }
    messages::mark_read(&state.db, auth.user.id, req.thread.unwrap_or(channel_id), req.message_id).await?;
    state.hub.send_to_user(auth.user.id, &ServerEvent::ReadUpdated { channel_id, thread: req.thread, message_id: req.message_id });
    // Okundu bilgisi sohbetin kendisi içindir; dizilerde gösterilmez.
    if req.thread.is_none() {
        send_receipt(&state, &auth.user, &place, req.message_id).await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Okundu bilgisi sadece DM ve gruplarda; gönderen de gören de ayarı açmış olmalı.
async fn send_receipt(state: &AppState, reader: &UserRow, place: &Place, message_id: Uuid) -> AppResult<()> {
    let Place::Conversation(id, ..) = place else { return Ok(()) };
    if !reader.send_read_receipts || check_not_blocked(state, place).await.is_err() {
        return Ok(());
    }
    let to: Vec<Uuid> = sqlx::query_scalar(
        "SELECT u.id FROM conversation_members m JOIN users u ON u.id = m.user_id
         WHERE m.conversation_id = $1 AND u.send_read_receipts AND u.id <> $2",
    )
    .bind(id)
    .bind(reader.id)
    .fetch_all(&state.db)
    .await?;
    state.hub.send_to(&to, &ServerEvent::ReadReceipt { channel_id: *id, user_id: reader.id, message_id });
    Ok(())
}

/// `GET /api/channels/{id}/reads`
pub async fn reads(State(state): State<AppState>, auth: AuthUser, Path(id): Path<Uuid>) -> AppResult<Json<Vec<ReadReceipt>>> {
    let place = place_for_user(&state, id, auth.user.id).await?;
    if !matches!(place, Place::Conversation(..)) || !auth.user.send_read_receipts || check_not_blocked(&state, &place).await.is_err() {
        return Ok(Json(vec![]));
    }
    let rows: Vec<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT r.user_id, r.last_read_id FROM conversation_members m
         JOIN users u ON u.id = m.user_id AND u.send_read_receipts
         JOIN read_states r ON r.user_id = m.user_id AND r.place_id = m.conversation_id
         WHERE m.conversation_id = $1 AND m.user_id <> $2",
    )
    .bind(id)
    .bind(auth.user.id)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(rows.into_iter().map(|(user_id, message_id)| ReadReceipt { user_id, message_id }).collect()))
}

/// `POST /api/channels/{id}/typing`. Ayarı kapalı olanınki hiç kimseye gitmez.
pub async fn typing(State(state): State<AppState>, auth: AuthUser, Path(id): Path<Uuid>, Query(q): Query<TypingQuery>) -> AppResult<StatusCode> {
    let place = place_for_user(&state, id, auth.user.id).await?;
    if auth.user.show_typing {
        check_can_write(&state, &place).await?;
        if let Some(root) = q.thread {
            check_thread(&state, id, root).await?;
        }
        place.broadcast_except(&state, auth.user.id, &ServerEvent::Typing { channel_id: id, thread: q.thread, user_id: auth.user.id }).await;
    }
    Ok(StatusCode::NO_CONTENT)
}
