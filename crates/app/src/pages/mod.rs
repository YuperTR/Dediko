//! Sayfalar: veri, mantık ve içerik. Çerçeveleri `layouts/` çizer.

mod auth;
mod call;
mod chat;
mod composer;
mod forward;
mod groups;
mod home;
mod invite;
mod message_parts;
mod moderation;
mod notifications;
mod panel;
mod polls;
mod roles;
mod server;
mod server_modals;
mod server_settings;
mod settings;
mod shortcuts;
mod voice;
mod social;

pub use auth::{Login, Register};
pub use chat::ChannelChat;
pub use groups::GroupModal;
pub use home::Home;
pub use invite::InvitePage;
pub use message_parts::{MessageActions, MessageContent, Reactions, ReplyQuote};
pub use call::{CallButtons, CallOverlay, on_signal as on_call_signal, reset as reset_call};
pub use notifications::{MutedIcon, ReadMark, SeenLine};
pub use panel::{HeaderTools, SavedButton, SidePanel};
pub use server::{Dialog, ServerDialogs, ServerPage, ServerPane, channel_glyph};
pub use server_modals::{CreateServerModal, JoinServerModal};
pub use server_settings::ServerSettingsPage;
pub use shortcuts::Shortcuts;
pub use settings::{Settings, StatusPicker};
pub use social::{DmPage, FriendsPage, ProfileModal};
