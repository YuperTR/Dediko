//! Sunucuyla konuşan istemci. Tüm düzenler bunu kullanır.

use shared::t;
use reqwest::{Method, RequestBuilder};
use serde::{Serialize, de::DeserializeOwned};
use shared::{
    ApiError, Attachment, Ban, BanMember, Category, Channel, Conversation, CreateCategory, CreateChannel, CreateGroup, CreateInvite, CreateRole, CreateServer, CallMessage, DeleteAccount, EditMessage, ForwardMessage,
    AuditEntry, AuditQuery, Automod, Invite, InvitePreview, LoginRequest, MarkRead, Me, Member, Message, MessageQuery, MuteMember, NotifyLevel, NotifyOverride, OpenConversation, Poll, PublicUser, Reaction, ReadReceipt, RegisterRequest, Relationship,
    Role, RoleOrder, SearchQuery, SendMessage, ServerDetail, SetNotify, ServerSummary, ThreadState, TypingQuery, Unread,
    UpdateCategory, UpdateChannel, UpdateGroup, UpdateProfile, UpdateRole, UpdateServer, UpdateSettings, UpdateStatus, UploadQuery, UserSearchQuery, Vote,
};
use uuid::Uuid;

/// Sunucunun adresi. Derleme sırasında `DEDIKO_API` ile değiştirilebilir.
pub const API_BASE: &str = match option_env!("DEDIKO_API") {
    Some(url) => url,
    None => "http://localhost:3000",
};

pub type ApiResult<T> = Result<T, ApiError>;

/// Arayüzün adresi; davet bağlantıları bununla oluşturulur.
pub const APP_BASE: &str = match option_env!("DEDIKO_APP") {
    Some(url) => url,
    None => "http://localhost:8080",
};

/// Sunucudaki bir dosyanın (ör. `/uploads/avatars/x.png`) tam adresi.
pub fn asset_url(path: &str) -> String {
    format!("{API_BASE}{path}")
}

fn request(method: Method, path: &str) -> RequestBuilder {
    let builder = reqwest::Client::new().request(method, format!("{API_BASE}/api{path}"));
    // Hata mesajları tarayıcının değil arayüzün dilinde gelsin.
    let builder = builder.header("Accept-Language", shared::ts!("tr", "en"));
    // Arayüz ile sunucu farklı portlarda; oturum çerezinin gönderilmesi için gerekli.
    #[cfg(target_arch = "wasm32")]
    let builder = builder.fetch_credentials_include();
    builder
}

fn network_error(err: reqwest::Error) -> ApiError {
    ApiError {
        code: "network".into(),
        message: t!("Sunucuya ulaşılamadı ({err}).", "Couldn't reach the server ({err})."),
    }
}

async fn send_raw(builder: RequestBuilder) -> ApiResult<reqwest::Response> {
    let res = builder.send().await.map_err(network_error)?;
    if res.status().is_success() {
        return Ok(res);
    }
    let status = res.status();
    Err(res.json::<ApiError>().await.unwrap_or_else(|_| ApiError {
        code: "http".into(),
        message: t!("Beklenmeyen sunucu yanıtı: {status}", "Unexpected server response: {status}"),
    }))
}

async fn send<T: DeserializeOwned>(builder: RequestBuilder) -> ApiResult<T> {
    send_raw(builder).await?.json().await.map_err(network_error)
}

async fn send_empty(builder: RequestBuilder) -> ApiResult<()> {
    send_raw(builder).await.map(|_| ())
}

async fn send_json<B: Serialize, T: DeserializeOwned>(method: Method, path: &str, body: &B) -> ApiResult<T> {
    send(request(method, path).json(body)).await
}

// ---- Kimlik doğrulama ----

pub async fn register(req: &RegisterRequest) -> ApiResult<Me> {
    send_json(Method::POST, "/auth/register", req).await
}

pub async fn login(req: &LoginRequest) -> ApiResult<Me> {
    send_json(Method::POST, "/auth/login", req).await
}

pub async fn logout() -> ApiResult<()> {
    send_empty(request(Method::POST, "/auth/logout")).await
}

/// Oturum açıksa kullanıcıyı, değilse `None` döndürür.
pub async fn me() -> ApiResult<Option<Me>> {
    match send(request(Method::GET, "/users/me")).await {
        Ok(me) => Ok(Some(me)),
        Err(e) if e.code == "unauthorized" => Ok(None),
        Err(e) => Err(e),
    }
}

// ---- Profil ve ayarlar ----

pub async fn update_profile(req: &UpdateProfile) -> ApiResult<Me> {
    send_json(Method::PATCH, "/users/me", req).await
}

pub async fn update_status(req: &UpdateStatus) -> ApiResult<Me> {
    send_json(Method::PUT, "/users/me/status", req).await
}

pub async fn update_settings(req: &UpdateSettings) -> ApiResult<Me> {
    send_json(Method::PATCH, "/users/me/settings", req).await
}

pub async fn upload_avatar(bytes: Vec<u8>, content_type: String) -> ApiResult<Me> {
    send(
        request(Method::PUT, "/users/me/avatar")
            .header("Content-Type", content_type)
            .body(bytes),
    )
    .await
}

pub async fn delete_avatar() -> ApiResult<Me> {
    send(request(Method::DELETE, "/users/me/avatar")).await
}


// ---- Sunucular ----

pub async fn servers() -> ApiResult<Vec<ServerSummary>> {
    send(request(Method::GET, "/servers")).await
}

pub async fn create_server(req: &CreateServer) -> ApiResult<ServerDetail> {
    send_json(Method::POST, "/servers", req).await
}

pub async fn server(id: Uuid) -> ApiResult<ServerDetail> {
    send(request(Method::GET, &format!("/servers/{id}"))).await
}

pub async fn update_server(id: Uuid, req: &UpdateServer) -> ApiResult<ServerDetail> {
    send_json(Method::PATCH, &format!("/servers/{id}"), req).await
}

pub async fn delete_server(id: Uuid) -> ApiResult<()> {
    send_empty(request(Method::DELETE, &format!("/servers/{id}"))).await
}

pub async fn upload_server_icon(id: Uuid, bytes: Vec<u8>, content_type: String) -> ApiResult<ServerDetail> {
    send(
        request(Method::PUT, &format!("/servers/{id}/icon"))
            .header("Content-Type", content_type)
            .body(bytes),
    )
    .await
}

pub async fn delete_server_icon(id: Uuid) -> ApiResult<ServerDetail> {
    send(request(Method::DELETE, &format!("/servers/{id}/icon"))).await
}

pub async fn members(server_id: Uuid) -> ApiResult<Vec<Member>> {
    send(request(Method::GET, &format!("/servers/{server_id}/members"))).await
}

pub async fn leave_server(id: Uuid) -> ApiResult<()> {
    send_empty(request(Method::POST, &format!("/servers/{id}/leave"))).await
}

// ---- Kategoriler ve kanallar ----

pub async fn create_category(server_id: Uuid, req: &CreateCategory) -> ApiResult<Category> {
    send_json(Method::POST, &format!("/servers/{server_id}/categories"), req).await
}

pub async fn update_category(id: Uuid, req: &UpdateCategory) -> ApiResult<Category> {
    send_json(Method::PATCH, &format!("/categories/{id}"), req).await
}

pub async fn delete_category(id: Uuid) -> ApiResult<()> {
    send_empty(request(Method::DELETE, &format!("/categories/{id}"))).await
}

pub async fn create_channel(server_id: Uuid, req: &CreateChannel) -> ApiResult<Channel> {
    send_json(Method::POST, &format!("/servers/{server_id}/channels"), req).await
}

pub async fn update_channel(id: Uuid, req: &UpdateChannel) -> ApiResult<Channel> {
    send_json(Method::PATCH, &format!("/channels/{id}"), req).await
}

pub async fn delete_channel(id: Uuid) -> ApiResult<()> {
    send_empty(request(Method::DELETE, &format!("/channels/{id}"))).await
}

// ---- Davetler ----

pub fn invite_link(code: &str) -> String {
    format!("{APP_BASE}/invite/{code}")
}

/// Kullanıcının yapıştırdığı bağlantıdan ya da koddan davet kodunu çıkarır.
pub fn parse_invite(input: &str) -> Option<String> {
    let code = input.trim().trim_end_matches('/').rsplit('/').next()?.trim();
    (!code.is_empty() && code.chars().all(|c| c.is_ascii_alphanumeric())).then(|| code.to_string())
}

pub async fn create_invite(server_id: Uuid, req: &CreateInvite) -> ApiResult<Invite> {
    send_json(Method::POST, &format!("/servers/{server_id}/invites"), req).await
}

pub async fn invites(server_id: Uuid) -> ApiResult<Vec<Invite>> {
    send(request(Method::GET, &format!("/servers/{server_id}/invites"))).await
}

pub async fn delete_invite(code: &str) -> ApiResult<()> {
    send_empty(request(Method::DELETE, &format!("/invites/{code}"))).await
}

pub async fn invite_preview(code: &str) -> ApiResult<InvitePreview> {
    send(request(Method::GET, &format!("/invites/{code}"))).await
}

pub async fn accept_invite(code: &str) -> ApiResult<ServerDetail> {
    send(request(Method::POST, &format!("/invites/{code}/accept"))).await
}

// ---- Arkadaşlar ve DM ----

pub async fn relationships() -> ApiResult<Vec<Relationship>> {
    send(request(Method::GET, "/relationships")).await
}

/// İstek gönderir; karşıdan bekleyen istek varsa kabul eder.
pub async fn add_friend(id: Uuid) -> ApiResult<Relationship> {
    send(request(Method::PUT, &format!("/friends/{id}"))).await
}

pub async fn remove_friend(id: Uuid) -> ApiResult<()> {
    send_empty(request(Method::DELETE, &format!("/friends/{id}"))).await
}

pub async fn block(id: Uuid) -> ApiResult<Relationship> {
    send(request(Method::PUT, &format!("/blocks/{id}"))).await
}

pub async fn unblock(id: Uuid) -> ApiResult<()> {
    send_empty(request(Method::DELETE, &format!("/blocks/{id}"))).await
}

pub async fn search_users(q: &str) -> ApiResult<Vec<PublicUser>> {
    send(request(Method::GET, "/users/search").query(&UserSearchQuery { q: q.into() })).await
}

pub async fn conversations() -> ApiResult<Vec<Conversation>> {
    send(request(Method::GET, "/conversations")).await
}

pub async fn open_conversation(user_id: Uuid) -> ApiResult<Conversation> {
    send_json(Method::POST, "/conversations", &OpenConversation { user_id }).await
}

// ---- Mesajlar (kanal ya da sohbet) ----

pub async fn messages(channel_id: Uuid, q: &MessageQuery) -> ApiResult<Vec<Message>> {
    send(request(Method::GET, &format!("/channels/{channel_id}/messages")).query(q)).await
}

pub async fn send_message(channel_id: Uuid, req: &SendMessage) -> ApiResult<Message> {
    send_json(Method::POST, &format!("/channels/{channel_id}/messages"), req).await
}

pub async fn edit_message(id: Uuid, content: String) -> ApiResult<Message> {
    send_json(Method::PATCH, &format!("/messages/{id}"), &EditMessage { content }).await
}

pub async fn delete_message(id: Uuid) -> ApiResult<()> {
    send_empty(request(Method::DELETE, &format!("/messages/{id}"))).await
}

/// Tepki verir (`on`) ya da geri alır; mesajın bütün tepkilerini döndürür.
pub async fn react(id: Uuid, emoji: &str, on: bool) -> ApiResult<Vec<Reaction>> {
    let method = if on { Method::PUT } else { Method::DELETE };
    send(request(method, &format!("/messages/{id}/reactions/{emoji}"))).await
}

pub async fn unread() -> ApiResult<Vec<Unread>> {
    send(request(Method::GET, "/unread")).await
}

pub async fn mark_read(channel_id: Uuid, thread: Option<Uuid>, message_id: Uuid) -> ApiResult<()> {
    send_empty(request(Method::PUT, &format!("/channels/{channel_id}/read")).json(&MarkRead { message_id, thread })).await
}

/// Takip ettiğim yanıt dizilerinin ilk mesajları.
pub async fn threads() -> ApiResult<Vec<Message>> {
    send(request(Method::GET, "/threads")).await
}

pub async fn thread(root: Uuid) -> ApiResult<ThreadState> {
    send(request(Method::GET, &format!("/threads/{root}"))).await
}

pub async fn pin(id: Uuid, on: bool) -> ApiResult<Message> {
    let method = if on { Method::PUT } else { Method::DELETE };
    send(request(method, &format!("/messages/{id}/pin"))).await
}

pub async fn pins(channel_id: Uuid) -> ApiResult<Vec<Message>> {
    send(request(Method::GET, &format!("/channels/{channel_id}/pins"))).await
}

pub async fn bookmarks() -> ApiResult<Vec<Message>> {
    send(request(Method::GET, "/bookmarks")).await
}

pub async fn bookmark(id: Uuid, on: bool) -> ApiResult<()> {
    let method = if on { Method::PUT } else { Method::DELETE };
    send_empty(request(method, &format!("/bookmarks/{id}"))).await
}

pub async fn search(q: &SearchQuery) -> ApiResult<Vec<Message>> {
    send(request(Method::GET, "/search").query(q)).await
}

pub async fn vote(id: Uuid, options: Vec<i32>) -> ApiResult<Poll> {
    send_json(Method::PUT, &format!("/messages/{id}/vote"), &Vote { options }).await
}

pub async fn forward(id: Uuid, to: Vec<Uuid>) -> ApiResult<Vec<Message>> {
    send_json(Method::POST, &format!("/messages/{id}/forward"), &ForwardMessage { to }).await
}

// ---- Bildirim, yazıyor, okundu, hesap ----

pub async fn notifications() -> ApiResult<Vec<NotifyOverride>> {
    send(request(Method::GET, "/notifications")).await
}

/// `level: None`: ayrı tercihi kaldırır.
pub async fn set_notify(target: Uuid, level: Option<NotifyLevel>) -> ApiResult<()> {
    send_empty(request(Method::PUT, &format!("/notifications/{target}")).json(&SetNotify { level })).await
}

pub async fn typing(channel_id: Uuid, thread: Option<Uuid>) -> ApiResult<()> {
    send_empty(request(Method::POST, &format!("/channels/{channel_id}/typing")).query(&TypingQuery { thread })).await
}

pub async fn reads(channel_id: Uuid) -> ApiResult<Vec<ReadReceipt>> {
    send(request(Method::GET, &format!("/channels/{channel_id}/reads"))).await
}

pub async fn delete_account(password: String) -> ApiResult<()> {
    send_empty(request(Method::POST, "/users/me/delete").json(&DeleteAccount { password })).await
}

// ---- Arama ----

pub fn call_url(conversation_id: Uuid) -> String {
    format!("{API_BASE}/api/calls/{conversation_id}")
}

pub async fn call_signal(conversation_id: Uuid, message: &CallMessage) -> ApiResult<()> {
    send_empty(request(Method::POST, &format!("/calls/{conversation_id}")).json(message)).await
}

// ---- Gruplar ----

pub async fn create_group(name: String, user_ids: Vec<Uuid>) -> ApiResult<Conversation> {
    send_json(Method::POST, "/groups", &CreateGroup { name, user_ids }).await
}

pub async fn rename_group(id: Uuid, name: String) -> ApiResult<Conversation> {
    send_json(Method::PATCH, &format!("/groups/{id}"), &UpdateGroup { name }).await
}

pub async fn add_to_group(id: Uuid, user_id: Uuid) -> ApiResult<Conversation> {
    send(request(Method::PUT, &format!("/groups/{id}/members/{user_id}"))).await
}

/// Kendi id'm verilirse gruptan ayrılırım.
pub async fn remove_from_group(id: Uuid, user_id: Uuid) -> ApiResult<()> {
    send_empty(request(Method::DELETE, &format!("/groups/{id}/members/{user_id}"))).await
}

// ---- Mesaj dosyaları ----

pub async fn upload_file(name: String, bytes: Vec<u8>, content_type: String) -> ApiResult<Attachment> {
    let content_type = if content_type.is_empty() { "application/octet-stream".into() } else { content_type };
    let req = request(Method::POST, "/attachments").query(&UploadQuery { name, voice_ms: None, voice_wave: None });
    send(req.header("Content-Type", content_type).body(bytes)).await
}

/// Yüklenip gönderilmeyen dosyayı siler.
pub async fn delete_file(id: Uuid) -> ApiResult<()> {
    send_empty(request(Method::DELETE, &format!("/attachments/{id}"))).await
}

/// Sesli mesajı `voice.js` kendisi yükler.
pub fn upload_url() -> String {
    format!("{API_BASE}/api/attachments")
}

pub fn file_url(id: Uuid) -> String {
    format!("{API_BASE}/api/attachments/{id}")
}

// ---- Roller ve moderasyon ----

pub async fn create_role(server_id: Uuid, req: &CreateRole) -> ApiResult<Role> {
    send_json(Method::POST, &format!("/servers/{server_id}/roles"), req).await
}

pub async fn update_role(id: Uuid, req: &UpdateRole) -> ApiResult<Role> {
    send_json(Method::PATCH, &format!("/roles/{id}"), req).await
}

pub async fn delete_role(id: Uuid) -> ApiResult<()> {
    send_empty(request(Method::DELETE, &format!("/roles/{id}"))).await
}

/// `role_ids`: en üstteki önce, @herkes hariç.
pub async fn reorder_roles(server_id: Uuid, role_ids: Vec<Uuid>) -> ApiResult<Vec<Role>> {
    send_json(Method::PUT, &format!("/servers/{server_id}/roles/order"), &RoleOrder { role_ids }).await
}

pub async fn set_member_role(server_id: Uuid, user_id: Uuid, role_id: Uuid, on: bool) -> ApiResult<Member> {
    let method = if on { Method::PUT } else { Method::DELETE };
    send(request(method, &format!("/servers/{server_id}/members/{user_id}/roles/{role_id}"))).await
}

pub async fn kick(server_id: Uuid, user_id: Uuid) -> ApiResult<()> {
    send_empty(request(Method::DELETE, &format!("/servers/{server_id}/members/{user_id}"))).await
}

/// `minutes: None`: süresiz susturma.
pub async fn mute(server_id: Uuid, user_id: Uuid, minutes: Option<i64>) -> ApiResult<Member> {
    send_json(Method::PUT, &format!("/servers/{server_id}/members/{user_id}/mute"), &MuteMember { minutes }).await
}

pub async fn unmute(server_id: Uuid, user_id: Uuid) -> ApiResult<Member> {
    send(request(Method::DELETE, &format!("/servers/{server_id}/members/{user_id}/mute"))).await
}

pub async fn audit(server_id: Uuid, q: &AuditQuery) -> ApiResult<Vec<AuditEntry>> {
    send(request(Method::GET, &format!("/servers/{server_id}/audit")).query(q)).await
}

pub async fn automod(server_id: Uuid) -> ApiResult<Automod> {
    send(request(Method::GET, &format!("/servers/{server_id}/automod"))).await
}

pub async fn set_automod(server_id: Uuid, rules: &Automod) -> ApiResult<Automod> {
    send_json(Method::PUT, &format!("/servers/{server_id}/automod"), rules).await
}

pub async fn bans(server_id: Uuid) -> ApiResult<Vec<Ban>> {
    send(request(Method::GET, &format!("/servers/{server_id}/bans"))).await
}

pub async fn ban(server_id: Uuid, user_id: Uuid, reason: String) -> ApiResult<()> {
    send_empty(request(Method::PUT, &format!("/servers/{server_id}/bans/{user_id}")).json(&BanMember { reason })).await
}

pub async fn unban(server_id: Uuid, user_id: Uuid) -> ApiResult<()> {
    send_empty(request(Method::DELETE, &format!("/servers/{server_id}/bans/{user_id}"))).await
}

pub async fn discover(q: &str) -> ApiResult<Vec<shared::DiscoverServer>> {
    send(request(Method::GET, "/discover").query(&UserSearchQuery { q: q.into() })).await
}

pub async fn join_server(id: Uuid) -> ApiResult<ServerDetail> {
    send(request(Method::POST, &format!("/servers/{id}/join"))).await
}

pub async fn admin_stats() -> ApiResult<shared::AdminStats> {
    send(request(Method::GET, "/admin/stats")).await
}

pub async fn admin_users(q: &str) -> ApiResult<Vec<shared::AdminUser>> {
    send(request(Method::GET, "/admin/users").query(&shared::AdminQuery { q: q.into() })).await
}

pub async fn admin_suspend(id: Uuid, suspend: bool) -> ApiResult<()> {
    let method = if suspend { Method::PUT } else { Method::DELETE };
    send_empty(request(method, &format!("/admin/users/{id}/suspend"))).await
}

pub async fn admin_servers(q: &str) -> ApiResult<Vec<shared::AdminServer>> {
    send(request(Method::GET, "/admin/servers").query(&shared::AdminQuery { q: q.into() })).await
}

pub async fn admin_delete_server(id: Uuid) -> ApiResult<()> {
    send_empty(request(Method::DELETE, &format!("/admin/servers/{id}"))).await
}

pub async fn voice_rooms() -> ApiResult<Vec<shared::VoiceRoom>> {
    send(request(Method::GET, "/voice")).await
}

pub async fn voice_join(room: Uuid, req: &shared::VoiceJoin) -> ApiResult<shared::VoiceRoom> {
    send(request(Method::POST, &format!("/voice/{room}/join")).json(req)).await
}

pub async fn voice_leave(req: &shared::VoiceMedia) -> ApiResult<()> {
    send_empty(request(Method::POST, "/voice/leave").json(req)).await
}

pub async fn voice_media(req: &shared::VoiceMedia) -> ApiResult<()> {
    send_empty(request(Method::PUT, "/voice/media").json(req)).await
}

pub async fn voice_signal(req: &shared::VoiceSignal) -> ApiResult<()> {
    send_empty(request(Method::POST, "/voice/signal").json(req)).await
}

pub async fn change_password(current: String, new: String) -> ApiResult<()> {
    send_empty(request(Method::PUT, "/users/me/password").json(&shared::ChangePassword { current, new })).await
}

pub async fn sessions() -> ApiResult<Vec<shared::SessionInfo>> {
    send(request(Method::GET, "/users/me/sessions")).await
}

pub async fn end_session(id: Uuid) -> ApiResult<()> {
    send_empty(request(Method::DELETE, &format!("/users/me/sessions/{id}"))).await
}

pub async fn end_other_sessions() -> ApiResult<()> {
    send_empty(request(Method::POST, "/users/me/sessions/others")).await
}

pub async fn admin_reset_password(id: Uuid) -> ApiResult<shared::TempPassword> {
    send(request(Method::POST, &format!("/admin/users/{id}/password"))).await
}

pub async fn voice_silence(room: Uuid, conn: u64, on: bool) -> ApiResult<()> {
    send_empty(request(Method::PUT, &format!("/voice/{room}/members/{conn}/silence")).json(&shared::VoiceSilence { on })).await
}

pub async fn voice_disconnect(room: Uuid, conn: u64) -> ApiResult<()> {
    send_empty(request(Method::DELETE, &format!("/voice/{room}/members/{conn}"))).await
}
