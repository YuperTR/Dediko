//! İstemci (app) ve sunucu (server) arasında ortak kullanılan tipler.
//! Bu crate hem tarayıcıda (WASM) hem sunucuda derlenir, o yüzden
//! sadece platformdan bağımsız bağımlılıklar kullanır.

use serde::{Deserialize, Serialize};

/// Kullanıcının seçtiği arayüz düzeni.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Layout {
    /// WhatsApp tarzı
    Chat,
    /// Discord tarzı
    #[default]
    Server,
    /// Slack tarzı
    Workspace,
}

impl Layout {
    pub const ALL: [Layout; 3] = [Layout::Chat, Layout::Server, Layout::Workspace];

    pub fn as_str(self) -> &'static str {
        match self {
            Layout::Chat => "chat",
            Layout::Server => "server",
            Layout::Workspace => "workspace",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Layout::Chat => "Sohbet düzeni",
            Layout::Server => "Sunucu düzeni",
            Layout::Workspace => "Çalışma alanı düzeni",
        }
    }
}

/// `GET /api/health` yanıtı.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Health {
    pub status: String,
    pub database: bool,
    pub version: String,
}
