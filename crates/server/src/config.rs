use anyhow::Context;

pub struct Config {
    pub database_url: String,
    pub addr: String,
    pub app_origin: String,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        Ok(Self {
            database_url: std::env::var("DATABASE_URL").context("DATABASE_URL tanımlı değil (.env dosyasına bakın)")?,
            addr: std::env::var("SERVER_ADDR").unwrap_or_else(|_| "127.0.0.1:3000".into()),
            app_origin: std::env::var("APP_ORIGIN").unwrap_or_else(|_| "http://localhost:8080".into()),
        })
    }
}
