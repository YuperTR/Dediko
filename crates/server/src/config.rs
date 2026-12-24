use std::path::PathBuf;

use anyhow::Context;

pub struct Config {
    pub database_url: String,
    pub addr: String,
    pub app_origin: String,
    /// Yüklenen dosyaların (avatar vb.) saklandığı klasör.
    pub upload_dir: PathBuf,
    /// HTTPS üzerinden yayındayken `true` olmalı (2. dönem).
    pub cookie_secure: bool,
    /// Yönetici paneline girebilen kullanıcı adları (küçük harfle).
    pub admin_users: Vec<String>,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let var = |name: &str, default: &str| std::env::var(name).unwrap_or_else(|_| default.into());
        Ok(Self {
            database_url: std::env::var("DATABASE_URL")
                .context("DATABASE_URL tanımlı değil (.env dosyasına bakın)")?,
            addr: var("SERVER_ADDR", "127.0.0.1:3000"),
            app_origin: var("APP_ORIGIN", "http://localhost:8080"),
            upload_dir: var("UPLOAD_DIR", "uploads").into(),
            cookie_secure: var("COOKIE_SECURE", "false") == "true",
            admin_users: var("ADMIN_USERS", "").split(',').map(|u| u.trim().to_lowercase()).filter(|u| !u.is_empty()).collect(),
        })
    }
}
