// === Imports
use axum::{
    routing::{delete, get, patch, post},
    Router,
};
use sqlx::postgres::PgPoolOptions;
use std::env;
use std::net::SocketAddr;
use tower_http::cors::{Any, CorsLayer};
use tracing::info;

mod crypto;
mod routes;
mod services;

use crypto::CryptoService;
use routes::{
    auth::{login, me, signup},
    oauth::{configure_oauth_platform, connect_platform, oauth_callback},
    rtmp_custom::{delete_destination, list_destinations, save_custom_rtmp, toggle_destination},
    stream::{
        get_stream_status, handle_stream_started, handle_stream_stopped, push_browser_chunk,
        start_browser_stream, start_test_stream, stop_user_stream, stream_ws_handler,
    },
};
use services::{
    facebook::FacebookService,
    fanout_manager::FanoutManager,
    twitch::TwitchService,
    youtube::YouTubeService,
};

// === Shared Application State
#[derive(Clone)]
pub struct AppState {
    pub db: sqlx::PgPool,
    pub crypto: CryptoService,
    pub jwt_secret: String,
    pub mediamtx_host: String,
    pub mediamtx_rtmp_port: String,
    pub twitch: TwitchService,
    pub youtube: YouTubeService,
    pub facebook: FacebookService,
    pub fanout: FanoutManager,
}

// === Main Server Entrypoint
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,vibecast_backend=debug".into()),
        )
        .init();

    let database_url = env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://vibecast:vibecast_secret@localhost:5432/vibecast_db".to_string());
    let port = env::var("PORT").unwrap_or_else(|_| "8080".to_string());
    let jwt_secret = env::var("JWT_SECRET").unwrap_or_else(|_| "vibecast_super_secret_jwt_key_default".to_string());
    let encryption_key_hex = env::var("ENCRYPTION_KEY_HEX")
        .unwrap_or_else(|_| "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".to_string());

    let mediamtx_host = env::var("MEDIAMTX_INGEST_HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
    let mediamtx_rtmp_port = env::var("MEDIAMTX_RTMP_PORT").unwrap_or_else(|_| "1935".to_string());

    let twitch_client_id = env::var("TWITCH_CLIENT_ID").unwrap_or_default();
    let twitch_client_secret = env::var("TWITCH_CLIENT_SECRET").unwrap_or_default();
    let twitch_redirect_uri = env::var("TWITCH_REDIRECT_URI")
        .unwrap_or_else(|_| "http://localhost:8080/api/oauth/callback/twitch".to_string());

    let google_client_id = env::var("GOOGLE_CLIENT_ID").unwrap_or_default();
    let google_client_secret = env::var("GOOGLE_CLIENT_SECRET").unwrap_or_default();
    let google_redirect_uri = env::var("GOOGLE_REDIRECT_URI")
        .unwrap_or_else(|_| "http://localhost:8080/api/oauth/callback/youtube".to_string());

    let fb_app_id = env::var("FACEBOOK_APP_ID").unwrap_or_default();
    let fb_app_secret = env::var("FACEBOOK_APP_SECRET").unwrap_or_default();
    let fb_redirect_uri = env::var("FACEBOOK_REDIRECT_URI")
        .unwrap_or_else(|_| "http://localhost:8080/api/oauth/callback/facebook".to_string());

    info!("Connecting to PostgreSQL at {}", database_url);
    let pool = PgPoolOptions::new()
        .max_connections(20)
        .connect(&database_url)
        .await?;

    info!("Running database schema migrations");
    sqlx::migrate!("./migrations").run(&pool).await?;

    let crypto = CryptoService::new(&encryption_key_hex)?;
    let twitch = TwitchService::new(twitch_client_id, twitch_client_secret, twitch_redirect_uri);
    let youtube = YouTubeService::new(google_client_id, google_client_secret, google_redirect_uri);
    let facebook = FacebookService::new(fb_app_id, fb_app_secret, fb_redirect_uri);
    let fanout = FanoutManager::new();

    let state = AppState {
        db: pool,
        crypto,
        jwt_secret,
        mediamtx_host,
        mediamtx_rtmp_port,
        twitch,
        youtube,
        facebook,
        fanout,
    };

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let app = Router::new()
        .route("/health", get(|| async { return "OK"; }))
        // Auth Routes
        .route("/api/auth/signup", post(signup))
        .route("/api/auth/login", post(login))
        .route("/api/auth/me", get(me))
        // OAuth Routes
        .route("/api/oauth/connect/:platform", get(connect_platform))
        .route("/api/oauth/configure/:platform", post(configure_oauth_platform))
        .route("/api/oauth/callback/:platform", get(oauth_callback))
        // Destination Management Routes
        .route("/api/destinations", get(list_destinations))
        .route("/api/destinations/custom", post(save_custom_rtmp))
        .route("/api/destinations/:id/toggle", patch(toggle_destination))
        .route("/api/destinations/:id", delete(delete_destination))
        // MediaMTX Webhooks & Fan-out Control
        .route("/api/internal/stream-started", post(handle_stream_started))
        .route("/api/internal/stream-stopped", post(handle_stream_stopped))
        .route("/api/stream/status", get(get_stream_status))
        .route("/api/stream/ws", get(stream_ws_handler))
        .route("/api/stream/browser/start", post(start_browser_stream))
        .route("/api/stream/browser/chunk", post(push_browser_chunk))
        .route("/api/stream/test/start", post(start_test_stream))
        .route("/api/stream/stop", post(stop_user_stream))
        .layer(cors)
        .with_state(state);

    let addr: SocketAddr = format!("0.0.0.0:{}", port).parse()?;
    info!("VibeCast Control Plane API listening on {}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;

    return Ok(());
}
