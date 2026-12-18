mod config;
mod routes;

use axum::http::{HeaderValue, Method, header};
use sqlx::{PgPool, postgres::PgPoolOptions};
use tower_http::{cors::CorsLayer, trace::TraceLayer};
use tracing_subscriber::EnvFilter;

/// Tüm handler'ların paylaştığı durum.
#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "server=debug,tower_http=info".into()),
        )
        .init();

    let config = config::Config::from_env()?;

    let db = PgPoolOptions::new()
        .max_connections(10)
        .connect(&config.database_url)
        .await?;
    sqlx::migrate!("./migrations").run(&db).await?;
    tracing::info!("veritabanı hazır, migration'lar uygulandı");

    // Arayüz (localhost:8080) ile sunucu (localhost:3000) farklı portlarda
    // çalıştığı için CORS gerekli. Cookie'ler için credentials açık.
    let cors = CorsLayer::new()
        .allow_origin(config.app_origin.parse::<HeaderValue>()?)
        .allow_methods([Method::GET, Method::POST, Method::PATCH, Method::PUT, Method::DELETE])
        .allow_headers([header::CONTENT_TYPE, header::AUTHORIZATION])
        .allow_credentials(true);

    let app = routes::router(AppState { db })
        .layer(cors)
        .layer(TraceLayer::new_for_http());

    let listener = tokio::net::TcpListener::bind(&config.addr).await?;
    tracing::info!("sunucu çalışıyor: http://{}", config.addr);
    axum::serve(listener, app).await?;
    Ok(())
}
