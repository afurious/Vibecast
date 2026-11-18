// === Imports
use axum::{
    extract::{ws::WebSocketUpgrade, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use tracing::{error, info};
use uuid::Uuid;

use crate::{
    routes::auth::AuthUser,
    services::fanout_manager::DestinationTarget,
    AppState,
};

// === Data Structures
#[derive(Debug, Deserialize)]
pub struct StreamWebhookPayload {
    pub ingest_key: String,
}

#[derive(Debug, Serialize)]
pub struct StreamStatusResponse {
    pub is_live: bool,
    pub active_destinations: usize,
    pub session_id: Option<Uuid>,
    pub started_at: Option<chrono::DateTime<Utc>>,
}

#[derive(sqlx::FromRow)]
struct ActiveAccountRow {
    platform: String,
    rtmp_ingest_url: String,
    encrypted_stream_key: Vec<u8>,
}

#[derive(sqlx::FromRow)]
struct ActiveSessionRow {
    id: Uuid,
    started_at: Option<chrono::DateTime<Utc>>,
}

// === Internal Media Server Webhook Handlers
pub async fn handle_stream_started(
    State(state): State<AppState>,
    Json(payload): Json<StreamWebhookPayload>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    info!("Stream started webhook received for key: {}", payload.ingest_key);

    let user_row: Option<(Uuid,)> = sqlx::query_as(
        r#"
        SELECT id FROM users WHERE ingest_stream_key = $1
        "#,
    )
    .bind(&payload.ingest_key)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
    })?;

    let user_id = match user_row {
        Some((id,)) => id,
        None => {
            error!("No user found for ingest key: {}", payload.ingest_key);
            return Err((
                StatusCode::NOT_FOUND,
                Json(serde_json::json!({ "error": "Unknown ingest stream key" })),
            ));
        }
    };

    // Retrieve all active destinations for this creator
    let accounts = sqlx::query_as::<_, ActiveAccountRow>(
        r#"
        SELECT platform, rtmp_ingest_url, encrypted_stream_key
        FROM connected_accounts
        WHERE user_id = $1 AND is_enabled = TRUE
        "#,
    )
    .bind(user_id)
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
    })?;

    let mut targets: Vec<DestinationTarget> = Vec::new();

    for acc in accounts {
        let stream_key_bytes = match state.crypto.decrypt(&acc.encrypted_stream_key) {
            Ok(k) => k,
            Err(e) => {
                error!("Failed to decrypt stream key for platform {}: {}", acc.platform, e);
                continue;
            }
        };

        let stream_key = match String::from_utf8(stream_key_bytes) {
            Ok(s) => s,
            Err(e) => {
                error!("Invalid UTF-8 stream key for platform {}: {}", acc.platform, e);
                continue;
            }
        };

        let mut base_url = acc.rtmp_ingest_url.trim().to_string();
        if !base_url.ends_with('/') {
            base_url.push('/');
        }
        let full_rtmp_url = format!("{}{}", base_url, stream_key);

        targets.push(DestinationTarget {
            platform: acc.platform,
            full_rtmp_url,
        });
    }

    let local_ingest_url = format!(
        "rtmp://{}:{}/live/{}",
        state.mediamtx_host, state.mediamtx_rtmp_port, payload.ingest_key
    );

    if let Err(e) = state
        .fanout
        .start_fanout_relay(&payload.ingest_key, &local_ingest_url, targets)
        .await
    {
        error!("Failed to start fan-out relay: {}", e);
        return Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        ));
    }

    let _ = sqlx::query(
        r#"
        INSERT INTO stream_sessions (user_id, status, started_at)
        VALUES ($1, 'live', NOW())
        "#,
    )
    .bind(user_id)
    .execute(&state.db)
    .await;

    return Ok(Json(serde_json::json!({ "status": "fanout_started" })));
}

pub async fn handle_stream_stopped(
    State(state): State<AppState>,
    Json(payload): Json<StreamWebhookPayload>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    info!("Stream stopped webhook received for key: {}", payload.ingest_key);

    let _ = state.fanout.stop_fanout_relay(&payload.ingest_key).await;

    let user_row: Option<(Uuid,)> = sqlx::query_as(
        r#"
        SELECT id FROM users WHERE ingest_stream_key = $1
        "#,
    )
    .bind(&payload.ingest_key)
    .fetch_optional(&state.db)
    .await
    .unwrap_or(None);

    if let Some((user_id,)) = user_row {
        let _ = sqlx::query(
            r#"
            UPDATE stream_sessions
            SET status = 'ended', ended_at = NOW()
            WHERE user_id = $1 AND status = 'live'
            "#,
        )
        .bind(user_id)
        .execute(&state.db)
        .await;
    }

    return Ok(Json(serde_json::json!({ "status": "fanout_stopped" })));
}

// === Creator Studio Stream Status Handlers
pub async fn get_stream_status(
    auth: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<StreamStatusResponse>, (StatusCode, Json<serde_json::Value>)> {
    let session_row = sqlx::query_as::<_, ActiveSessionRow>(
        r#"
        SELECT id, started_at
        FROM stream_sessions
        WHERE user_id = $1 AND status = 'live'
        ORDER BY started_at DESC
        LIMIT 1
        "#,
    )
    .bind(auth.user_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
    })?;

    let active_count: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*)
        FROM connected_accounts
        WHERE user_id = $1 AND is_enabled = TRUE
        "#,
    )
    .bind(auth.user_id)
    .fetch_one(&state.db)
    .await
    .unwrap_or(0);

    let is_live = session_row.is_some();
    let (session_id, started_at) = match session_row {
        Some(s) => (Some(s.id), s.started_at),
        None => (None, None),
    };

    return Ok(Json(StreamStatusResponse {
        is_live,
        active_destinations: active_count as usize,
        session_id,
        started_at,
    }));
}

pub async fn stream_ws_handler(
    ws: WebSocketUpgrade,
    auth: AuthUser,
    State(_state): State<AppState>,
) -> impl IntoResponse {
    return ws.on_upgrade(move |mut socket| async move {
        // Simple ping-pong loop for real-time live events and notifications
        while let Some(msg) = socket.recv().await {
            if let Ok(msg) = msg {
                if msg.to_text().unwrap_or("").contains("ping") {
                    let _ = socket
                        .send(axum::extract::ws::Message::Text(
                            format!("{{\"type\":\"pong\",\"userId\":\"{}\"}}", auth.user_id)
                        ))
                        .await;
                }
            } else {
                break;
            }
        }
    });
}
