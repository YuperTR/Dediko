//! Denetim kaydı ve otomatik moderasyon. İkisini de "sunucuyu yönet" izni olanlar görür.

use axum::{
    Json,
    extract::{Path, Query, State},
};
use chrono::{DateTime, Utc};
use shared::{
    AUDIT_PAGE, AuditAction, AuditEntry, AuditQuery, Automod, MessageAuthor, Perm, REPEAT_MESSAGES, REPEAT_WINDOW_SECONDS, SPAM_MESSAGES,
    SPAM_WINDOW_SECONDS, markdown, ts,
};
use uuid::Uuid;

use super::messages::Place;
use crate::{
    AppState,
    auth::AuthUser,
    db::access::Access,
    error::{AppError, AppResult},
};

/// Kayda bir satır ekler. Kayıt yazılamazsa işlem yine de tamamlanmış sayılır.
pub async fn log(
    state: &AppState,
    server_id: Uuid,
    actor: Option<Uuid>,
    action: AuditAction,
    target: Option<&str>,
    user: Option<Uuid>,
    extra: Option<&str>,
) {
    let result = sqlx::query(
        "INSERT INTO audit_log (id, server_id, actor_id, action, target, user_id, extra) VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(Uuid::now_v7())
    .bind(server_id)
    .bind(actor)
    .bind(action.as_str())
    .bind(target)
    .bind(user)
    .bind(extra)
    .execute(&state.db)
    .await;
    if let Err(e) = result {
        tracing::error!("denetim kaydı yazılamadı: {e}");
    }
}

type Author = (Option<Uuid>, Option<String>, Option<String>, Option<String>);

fn author((id, username, display_name, avatar_url): Author) -> Option<MessageAuthor> {
    Some(MessageAuthor { id: id?, username: username?, display_name, avatar_url })
}

/// `GET /api/servers/{id}/audit`: en yeni önce, sayfa sayfa.
pub async fn list(State(state): State<AppState>, auth: AuthUser, Path(server_id): Path<Uuid>, Query(q): Query<AuditQuery>) -> AppResult<Json<Vec<AuditEntry>>> {
    Access::require(&state.db, server_id, auth.user.id, Perm::ManageServer).await?;
    #[allow(clippy::type_complexity)]
    let rows: Vec<(Uuid, String, Option<String>, Option<String>, DateTime<Utc>, Option<Uuid>, Option<String>, Option<String>, Option<String>, Option<Uuid>, Option<String>, Option<String>, Option<String>)> =
        sqlx::query_as(
            "SELECT l.id, l.action, l.target, l.extra, l.created_at,
                    a.id, a.username, a.display_name, a.avatar_url, u.id, u.username, u.display_name, u.avatar_url
             FROM audit_log l LEFT JOIN users a ON a.id = l.actor_id LEFT JOIN users u ON u.id = l.user_id
             WHERE l.server_id = $1 AND ($2::uuid IS NULL OR l.id < $2) AND ($3::text IS NULL OR l.action = $3)
               AND ($4::uuid IS NULL OR l.actor_id = $4)
             ORDER BY l.id DESC LIMIT $5",
        )
        .bind(server_id)
        .bind(q.before)
        .bind(q.action.map(|a| a.as_str()))
        .bind(q.actor)
        .bind(AUDIT_PAGE)
        .fetch_all(&state.db)
        .await?;
    Ok(Json(
        rows.into_iter()
            .filter_map(|(id, action, target, extra, created_at, a1, a2, a3, a4, u1, u2, u3, u4)| {
                Some(AuditEntry {
                    id,
                    action: AuditAction::parse(&action)?,
                    actor: author((a1, a2, a3, a4)),
                    target,
                    user: author((u1, u2, u3, u4)),
                    extra,
                    created_at,
                })
            })
            .collect(),
    ))
}

async fn rules(state: &AppState, server_id: Uuid) -> AppResult<Automod> {
    let row: Option<(Vec<String>, bool, bool, Option<i32>)> =
        sqlx::query_as("SELECT words, block_links, spam, max_mentions FROM automod_rules WHERE server_id = $1")
            .bind(server_id)
            .fetch_optional(&state.db)
            .await?;
    Ok(row.map(|(words, block_links, spam, max_mentions)| Automod { words, block_links, spam, max_mentions }).unwrap_or_default())
}

/// `GET /api/servers/{id}/automod`
pub async fn get_automod(State(state): State<AppState>, auth: AuthUser, Path(server_id): Path<Uuid>) -> AppResult<Json<Automod>> {
    Access::require(&state.db, server_id, auth.user.id, Perm::ManageServer).await?;
    Ok(Json(rules(&state, server_id).await?))
}

/// `PUT /api/servers/{id}/automod`
pub async fn set_automod(State(state): State<AppState>, auth: AuthUser, Path(server_id): Path<Uuid>, Json(req): Json<Automod>) -> AppResult<Json<Automod>> {
    Access::require(&state.db, server_id, auth.user.id, Perm::ManageServer).await?;
    let new = req.clean().map_err(|m| AppError::bad_request("invalid_automod", m))?;
    let old = rules(&state, server_id).await?;
    if new == old {
        return Ok(Json(new));
    }
    sqlx::query(
        "INSERT INTO automod_rules (server_id, words, block_links, spam, max_mentions) VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (server_id) DO UPDATE SET words = EXCLUDED.words, block_links = EXCLUDED.block_links,
            spam = EXCLUDED.spam, max_mentions = EXCLUDED.max_mentions",
    )
    .bind(server_id)
    .bind(&new.words)
    .bind(new.block_links)
    .bind(new.spam)
    .bind(new.max_mentions)
    .execute(&state.db)
    .await?;
    let changed: Vec<&str> = [
        (new.words != old.words, "words"),
        (new.block_links != old.block_links, "links"),
        (new.spam != old.spam, "spam"),
        (new.max_mentions != old.max_mentions, "mentions"),
    ]
    .into_iter()
    .filter_map(|(c, k)| c.then_some(k))
    .collect();
    log(&state, server_id, Some(auth.user.id), AuditAction::AutomodUpdated, None, None, Some(&changed.join(","))).await;
    Ok(Json(new))
}

/// Kanala yazılacak mesajı kurallarla denetler. Takılırsa kayda geçer ve gönderilmez.
/// `mentions`: anılan kişi ve rol sayısı. DM'lerde ve "mesajları yönet" izni olanlarda denetim yok.
pub async fn check(state: &AppState, place: &Place, me: Uuid, content: &str, mentions: usize) -> AppResult<()> {
    let Place::Channel(channel, access) = place else { return Ok(()) };
    if access.in_channel(channel).has(Perm::ManageMessages) {
        return Ok(());
    }
    let rules = rules(state, channel.server_id).await?;
    if rules.is_off() {
        return Ok(());
    }
    let (rule, message) = if let Some(word) = rules.blocked_word(content) {
        (format!("word:{word}"), ts!("Mesajında bu sunucuda yasaklı bir kelime var.", "Your message contains a word that's blocked on this server."))
    } else if rules.block_links && !markdown::links(content).is_empty() {
        ("links".into(), ts!("Bu sunucuda bağlantı paylaşılamıyor.", "Links can't be shared on this server."))
    } else if rules.max_mentions.is_some_and(|n| mentions > n as usize) {
        ("mentions".into(), ts!("Bir mesajda bu kadar çok kişi anılamaz.", "You can't mention that many people in one message."))
    } else if rules.spam && is_spam(state, channel.server_id, me, content).await? {
        ("spam".into(), ts!("Çok hızlı ya da aynı mesajı tekrar tekrar gönderiyorsun. Biraz bekle.", "You're sending messages too fast or repeating yourself. Wait a moment."))
    } else {
        return Ok(());
    };
    log(state, channel.server_id, None, AuditAction::AutomodBlocked, Some(&format!("#{}", channel.name)), Some(me), Some(&rule)).await;
    Err(AppError::bad_request("automod", message))
}

async fn is_spam(state: &AppState, server_id: Uuid, me: Uuid, content: &str) -> AppResult<bool> {
    let (recent, repeated): (i64, i64) = sqlx::query_as(
        "SELECT count(*) FILTER (WHERE m.created_at > now() - make_interval(secs => $4)),
                count(*) FILTER (WHERE $3 <> '' AND m.content = $3 AND m.created_at > now() - make_interval(secs => $5))
         FROM messages m JOIN channels c ON c.id = m.channel_id
         WHERE m.author_id = $2 AND c.server_id = $1 AND m.created_at > now() - make_interval(secs => GREATEST($4, $5))",
    )
    .bind(server_id)
    .bind(me)
    .bind(content)
    .bind(SPAM_WINDOW_SECONDS as f64)
    .bind(REPEAT_WINDOW_SECONDS as f64)
    .fetch_one(&state.db)
    .await?;
    Ok(recent >= SPAM_MESSAGES || repeated >= REPEAT_MESSAGES)
}
