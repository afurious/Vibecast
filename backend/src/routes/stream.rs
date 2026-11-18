// === Imports
use axum::{
    body::Bytes,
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

#[derive(Debug, Deserialize)]
pub struct StartStreamMetadataPayload {
    pub title: String,
    pub description: String,
}

#[derive(Debug, Serialize)]
pub struct StreamStatusResponse {
    pub is_live: bool,
    pub active_destinations: usize,
    pub session_id: Option<Uuid>,
    pub started_at: Option<chrono::DateTime<Utc>>,
    pub title: Option<String>,
    pub description: Option<String>,
}

#[derive(sqlx::FromRow)]
struct ActiveAccountRow {
    id: Uuid,
    platform: String,
    rtmp_ingest_url: String,
    encrypted_stream_key: Vec<u8>,
    encrypted_access_token: Option<Vec<u8>>,
}

#[derive(sqlx::FromRow)]
struct ActiveSessionRow {
    id: Uuid,
    started_at: Option<chrono::DateTime<Utc>>,
    title: Option<String>,
    description: Option<String>,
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

    let (meta_title, meta_desc) = state
        .fanout
        .get_stream_metadata(&payload.ingest_key)
        .await
        .map(|(t, d)| (Some(t), Some(d)))
        .unwrap_or((None, None));

    let live_title = meta_title
        .clone()
        .unwrap_or_else(|| "VibeCast Live Broadcast".to_string());
    let live_desc = meta_desc
        .clone()
        .unwrap_or_else(|| "Broadcasting live via VibeCast".to_string());

    // Retrieve all active destinations for this creator
    let accounts = sqlx::query_as::<_, ActiveAccountRow>(
        r#"
        SELECT id, platform, rtmp_ingest_url, encrypted_stream_key, encrypted_access_token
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

        let mut stream_key = match String::from_utf8(stream_key_bytes) {
            Ok(s) => s,
            Err(e) => {
                error!("Invalid UTF-8 stream key for platform {}: {}", acc.platform, e);
                continue;
            }
        };

        let mut base_url = acc.rtmp_ingest_url.trim().to_string();

        // If Twitch has an Access Token, automatically update the Twitch stream title
        if acc.platform == "twitch" {
            if let Some(access_token) = acc
                .encrypted_access_token
                .as_ref()
                .and_then(|enc| state.crypto.decrypt(enc).ok())
                .and_then(|bytes| String::from_utf8(bytes).ok())
                .filter(|t| !t.trim().is_empty())
            {
                let _ = state.twitch.update_channel_title(&access_token, &live_title).await;
            }
        }

        // If Facebook has an Access Token, automatically create a LIVE_NOW post with the user's Title & Description
        if acc.platform == "facebook" {
            let maybe_token = acc
                .encrypted_access_token
                .as_ref()
                .and_then(|enc| state.crypto.decrypt(enc).ok())
                .and_then(|bytes| String::from_utf8(bytes).ok())
                .filter(|t| !t.trim().is_empty())
                .or_else(|| {
                    if stream_key.starts_with("EAA") {
                        Some(stream_key.clone())
                    } else {
                        None
                    }
                });

            if let Some(access_token) = maybe_token {
                info!(
                    "Creating automatic Facebook LIVE_NOW broadcast with title '{}'",
                    live_title
                );
                match state
                    .facebook
                    .create_live_stream_endpoint(&access_token, &live_title, &live_desc)
                    .await
                {
                    Ok((new_url, new_key)) => {
                        base_url = new_url;
                        stream_key = new_key;
                        if let Ok(enc_key) = state.crypto.encrypt(stream_key.as_bytes()) {
                            let _ = sqlx::query(
                                "UPDATE connected_accounts SET rtmp_ingest_url = $1, encrypted_stream_key = $2 WHERE id = $3",
                            )
                            .bind(&base_url)
                            .bind(&enc_key)
                            .bind(acc.id)
                            .execute(&state.db)
                            .await;
                        }
                    }
                    Err(e) => {
                        error!("Facebook LIVE_NOW auto-creation failed: {}", e);
                    }
                }
            }
        }

        if stream_key == "auto_live_api" || stream_key.is_empty() {
            error!(
                "No valid stream key resolved for platform {} (check token/permissions)",
                acc.platform
            );
            continue;
        }

        let full_rtmp_url = if stream_key.starts_with("auto_oauth_") {
            format!(
                "rtmp://{}:{}/egress/{}",
                state.mediamtx_host, state.mediamtx_rtmp_port, stream_key
            )
        } else {
            if !base_url.ends_with('/') {
                base_url.push('/');
            }
            format!("{}{}", base_url, stream_key)
        };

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
        INSERT INTO stream_sessions (user_id, status, started_at, title, description)
        VALUES ($1, 'live', NOW(), $2, $3)
        "#,
    )
    .bind(user_id)
    .bind(meta_title)
    .bind(meta_desc)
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
        SELECT id, started_at, title, description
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
    let (session_id, started_at, title, description) = match session_row {
        Some(s) => (Some(s.id), s.started_at, s.title, s.description),
        None => (None, None, None, None),
    };

    return Ok(Json(StreamStatusResponse {
        is_live,
        active_destinations: active_count as usize,
        session_id,
        started_at,
        title,
        description,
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

// === Browser & Test Broadcast Handlers
async fn lookup_user_ingest_key(
    state: &AppState,
    user_id: Uuid,
) -> Result<String, (StatusCode, Json<serde_json::Value>)> {
    let row: Option<(String,)> = sqlx::query_as(
        r#"
        SELECT ingest_stream_key FROM users WHERE id = $1
        "#,
    )
    .bind(user_id)
    .fetch_optional(&state.db)
    .await
    .map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
    })?;

    match row {
        Some((key,)) => Ok(key),
        None => Err((
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": "User not found" })),
        )),
    }
}

pub async fn start_browser_stream(
    auth: AuthUser,
    State(state): State<AppState>,
    Json(payload): Json<StartStreamMetadataPayload>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let title = payload.title.trim();
    let description = payload.description.trim();
    if title.is_empty() || description.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Stream title and description are required before going live" })),
        ));
    }

    let ingest_key = lookup_user_ingest_key(&state, auth.user_id).await?;
    let local_ingest_url = format!(
        "rtmp://{}:{}/live/{}",
        state.mediamtx_host, state.mediamtx_rtmp_port, ingest_key
    );

    state
        .fanout
        .start_browser_ingest(&ingest_key, &local_ingest_url, title, description)
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": e.to_string() })),
            )
        })?;

    return Ok(Json(serde_json::json!({
        "status": "browser_ingest_ready",
        "ingest_key": ingest_key,
        "title": title,
        "description": description
    })));
}

pub async fn push_browser_chunk(
    auth: AuthUser,
    State(state): State<AppState>,
    body: Bytes,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let ingest_key = lookup_user_ingest_key(&state, auth.user_id).await?;

    state
        .fanout
        .write_browser_chunk(&ingest_key, &body)
        .await
        .map_err(|e| {
            (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({ "error": e.to_string() })),
            )
        })?;

    return Ok(Json(serde_json::json!({ "ok": true })));
}

pub async fn start_test_stream(
    auth: AuthUser,
    State(state): State<AppState>,
    Json(payload): Json<StartStreamMetadataPayload>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let title = payload.title.trim();
    let description = payload.description.trim();
    if title.is_empty() || description.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Stream title and description are required before going live" })),
        ));
    }

    let ingest_key = lookup_user_ingest_key(&state, auth.user_id).await?;
    let local_ingest_url = format!(
        "rtmp://{}:{}/live/{}",
        state.mediamtx_host, state.mediamtx_rtmp_port, ingest_key
    );

    state
        .fanout
        .start_test_ingest(&ingest_key, &local_ingest_url, title, description)
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": e.to_string() })),
            )
        })?;

    return Ok(Json(serde_json::json!({
        "status": "test_stream_started",
        "ingest_key": ingest_key,
        "title": title,
        "description": description
    })));
}

pub async fn stop_user_stream(
    auth: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let ingest_key = lookup_user_ingest_key(&state, auth.user_id).await?;

    let _ = state.fanout.stop_source_ingest(&ingest_key).await;
    let _ = state.fanout.stop_fanout_relay(&ingest_key).await;

    let _ = sqlx::query(
        r#"
        UPDATE stream_sessions
        SET status = 'ended', ended_at = NOW()
        WHERE user_id = $1 AND status = 'live'
        "#,
    )
    .bind(auth.user_id)
    .execute(&state.db)
    .await;

    return Ok(Json(serde_json::json!({ "status": "stopped" })));
}
