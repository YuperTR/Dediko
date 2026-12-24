pub mod admin;
mod attachments;
mod audit;
mod auth;
mod calls;
mod channels;
mod groups;
mod health;
mod invites;
mod message_extras;
mod messages;
mod moderation;
mod notifications;
mod roles;
mod servers;
mod social;
mod users;
mod voice;
pub mod ws;

use axum::{
    Router,
    extract::DefaultBodyLimit,
    routing::{delete, get, patch, post, put},
};
use shared::{ATTACHMENT_MAX_BYTES, AVATAR_MAX_BYTES};
use tower_http::services::ServeDir;

use crate::AppState;

pub use messages::{load_one, place_for_user};

pub fn router(state: AppState) -> Router {
    // Resim yüklenen uç noktalar için gövde sınırı (varsayılan 2 MB).
    let image_limit = || DefaultBodyLimit::max(AVATAR_MAX_BYTES + 1024);

    let api = Router::new()
        .route("/health", get(health::health))
        // Kimlik doğrulama
        .route("/auth/register", post(auth::register))
        .route("/auth/login", post(auth::login))
        .route("/auth/logout", post(auth::logout))
        // Kullanıcılar
        .route("/users/me", get(users::me).patch(users::update_profile))
        .route("/users/me/status", put(users::update_status))
        .route("/users/me/settings", patch(users::update_settings))
        .route("/users/me/avatar", put(users::upload_avatar).delete(users::delete_avatar).layer(image_limit()))
        .route("/users/me/delete", post(users::delete_account))
        .route("/users/me/password", put(users::change_password))
        .route("/users/me/sessions", get(users::sessions))
        .route("/users/me/sessions/others", post(users::end_other_sessions))
        .route("/users/me/sessions/{id}", delete(users::end_session))
        .route("/notifications", get(notifications::list))
        .route("/notifications/{id}", put(notifications::set))
        .route("/users/search", get(social::search_users))
        .route("/users/{id}", get(users::get_user))
        // Arkadaşlık, engelleme, DM
        .route("/relationships", get(social::relationships))
        .route("/friends/{id}", put(social::add_friend).delete(social::remove_friend))
        .route("/blocks/{id}", put(social::block).delete(social::unblock))
        .route("/conversations", get(social::conversations).post(social::open_conversation))
        .route("/groups", post(groups::create))
        .route("/groups/{id}", patch(groups::rename))
        .route("/groups/{id}/members/{user}", put(groups::add).delete(groups::remove))
        // Sunucular
        .route("/servers", get(servers::list).post(servers::create))
        .route("/servers/{id}", get(servers::get).patch(servers::update).delete(servers::delete))
        .route("/servers/{id}/icon", put(servers::upload_icon).delete(servers::delete_icon).layer(image_limit()))
        .route("/servers/{id}/members", get(servers::members))
        .route("/servers/{id}/leave", post(servers::leave))
        .route("/servers/{id}/join", post(servers::join))
        .route("/discover", get(servers::discover))
        .route("/voice", get(voice::rooms))
        .route("/voice/{room}/join", post(voice::join))
        .route("/voice/leave", post(voice::leave))
        .route("/voice/media", put(voice::media))
        .route("/voice/signal", post(voice::signal))
        .route("/voice/{room}/members/{conn}", delete(voice::disconnect))
        .route("/voice/{room}/members/{conn}/silence", put(voice::silence))
        .route("/admin/stats", get(admin::stats))
        .route("/admin/users", get(admin::users))
        .route("/admin/users/{id}/suspend", put(admin::suspend).delete(admin::unsuspend))
        .route("/admin/users/{id}/password", post(admin::reset_password))
        .route("/admin/servers", get(admin::servers))
        .route("/admin/servers/{id}", delete(admin::delete_server))
        .route("/servers/{id}/categories", post(channels::create_category))
        .route("/servers/{id}/channels", post(channels::create_channel))
        .route("/servers/{id}/invites", get(invites::list).post(invites::create))
        // Roller ve moderasyon
        .route("/servers/{id}/roles", post(roles::create))
        .route("/servers/{id}/roles/order", put(roles::reorder))
        .route("/roles/{id}", patch(roles::update).delete(roles::delete))
        .route("/servers/{id}/members/{user}", delete(moderation::kick))
        .route("/servers/{id}/members/{user}/roles/{role}", put(roles::assign).delete(roles::unassign))
        .route("/servers/{id}/members/{user}/mute", put(moderation::mute).delete(moderation::unmute))
        .route("/servers/{id}/bans", get(moderation::bans))
        .route("/servers/{id}/audit", get(audit::list))
        .route("/servers/{id}/automod", get(audit::get_automod).put(audit::set_automod))
        .route("/servers/{id}/bans/{user}", put(moderation::ban).delete(moderation::unban))
        // Kategoriler ve kanallar
        .route("/categories/{id}", patch(channels::update_category).delete(channels::delete_category))
        .route("/channels/{id}", patch(channels::update_channel).delete(channels::delete_channel))
        // Mesajlar: id bir kanal ya da sohbet (DM) olabilir
        .route("/channels/{id}/messages", get(messages::list).post(messages::send))
        .route("/channels/{id}/read", put(messages::mark_read))
        .route("/channels/{id}/reads", get(messages::reads))
        .route("/calls/{id}", post(calls::signal))
        .route("/channels/{id}/typing", post(messages::typing))
        .route("/unread", get(messages::unread))
        .route("/threads", get(message_extras::threads))
        .route("/threads/{id}", get(messages::thread))
        .route("/messages/{id}", patch(messages::edit).delete(messages::delete))
        .route("/messages/{id}/reactions/{emoji}", put(messages::add_reaction).delete(messages::remove_reaction))
        .route("/messages/{id}/pin", put(message_extras::pin).delete(message_extras::unpin))
        .route("/messages/{id}/vote", put(message_extras::vote))
        .route("/messages/{id}/forward", post(message_extras::forward))
        .route("/channels/{id}/pins", get(message_extras::pins))
        .route("/bookmarks", get(message_extras::bookmarks))
        .route("/bookmarks/{id}", put(message_extras::save).delete(message_extras::unsave))
        .route("/search", get(message_extras::search))
        // Mesajlara eklenen dosyalar
        .route("/attachments", post(attachments::upload).layer(DefaultBodyLimit::max(ATTACHMENT_MAX_BYTES + 1024)))
        .route("/attachments/{id}", get(attachments::download).delete(attachments::delete))
        // Davetler
        .route("/invites/{code}", get(invites::preview).delete(invites::delete))
        .route("/invites/{code}/accept", post(invites::accept))
        // Gerçek zamanlı olaylar
        .route("/ws", get(ws::ws));

    Router::new()
        .nest("/api", api)
        // Sadece herkese açık klasörler; mesaj dosyaları (`files/`) buradan verilmez.
        .nest_service("/uploads/avatars", ServeDir::new(state.config.upload_dir.join("avatars")))
        .nest_service("/uploads/icons", ServeDir::new(state.config.upload_dir.join("icons")))
        .nest_service("/uploads/previews", ServeDir::new(state.config.upload_dir.join("previews")))
        .with_state(state)
}
