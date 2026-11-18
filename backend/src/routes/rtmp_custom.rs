// === Imports
use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    routes::auth::AuthUser,
    AppState,
};

// === Data Structures
#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct DestinationItem {
    pub id: Uuid,
    pub platform: String,
    pub platform_username: Option<String>,
    pub rtmp_ingest_url: String,
    pub is_enabled: bool,
    pub token_expires_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CustomRtmpRequest {
    pub platform: String,
    pub rtmp_ingest_url: String,
    pub stream_key: String,
    pub access_token: Option<String>,
    pub platform_username: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ToggleDestinationRequest {
    pub is_enabled: bool,
}

// === Destination Handlers
pub async fn list_destinations(
    auth: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<DestinationItem>>, (StatusCode, Json<serde_json::Value>)> {
    let destinations = sqlx::query_as::<_, DestinationItem>(
        r#"
        SELECT
            id, platform, platform_username, rtmp_ingest_url,
            is_enabled, token_expires_at, created_at
        FROM connected_accounts
        WHERE user_id = $1
        ORDER BY created_at ASC
        "#,
    )
    .bind(auth.user_id)
    .fetch_all(&state.db)
    .await
    .map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
    })?;

    return Ok(Json(destinations));
}

pub async fn save_custom_rtmp(
    auth: AuthUser,
    State(state): State<AppState>,
    Json(payload): Json<CustomRtmpRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let platform = payload.platform.to_lowercase();
    let valid_platforms = [
        "tiktok", "instagram", "kick", "custom", "twitch", "youtube", "facebook", "bigo", "bigolive", "x", "twitter",
    ];
    if !valid_platforms.contains(&platform.as_str()) {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Invalid streaming platform" })),
        ));
    }

    let raw_access_token = payload
        .access_token
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            let sk = payload.stream_key.trim();
            if platform == "facebook" && sk.starts_with("EAA") {
                Some(sk)
            } else {
                None
            }
        });

    let effective_stream_key = if !payload.stream_key.trim().is_empty()
        && !(platform == "facebook" && payload.stream_key.trim().starts_with("EAA"))
    {
        payload.stream_key.trim()
    } else if raw_access_token.is_some() {
        "auto_live_api"
    } else {
        ""
    };

    if payload.rtmp_ingest_url.trim().is_empty() || effective_stream_key.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Server URL and either Stream Key or Access Token are required" })),
        ));
    }

    let encrypted_stream_key = state
        .crypto
        .encrypt(effective_stream_key.as_bytes())
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": format!("Encryption failure: {}", e) })),
            )
        })?;

    let encrypted_access_token: Option<Vec<u8>> = match raw_access_token {
        Some(tok) => Some(state.crypto.encrypt(tok.as_bytes()).map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": format!("Token encryption failure: {}", e) })),
            )
        })?),
        None => None,
    };

    let username = if let Some(u) = payload.platform_username {
        u
    } else if let (true, Some(tok)) = (platform == "facebook", raw_access_token) {
        match state.facebook.fetch_user_profile(tok).await {
            Ok(name) => format!("{} (Auto-Live)", name),
            Err(_) => "Facebook Auto-Live".to_string(),
        }
    } else {
        format!("{}_user", platform)
    };

    sqlx::query(
        r#"
        INSERT INTO connected_accounts (
            user_id, platform, platform_username,
            encrypted_access_token, rtmp_ingest_url, encrypted_stream_key, is_enabled
        ) VALUES ($1, $2, $3, $4, $5, $6, TRUE)
        ON CONFLICT (user_id, platform)
        DO UPDATE SET
            platform_username = EXCLUDED.platform_username,
            encrypted_access_token = EXCLUDED.encrypted_access_token,
            rtmp_ingest_url = EXCLUDED.rtmp_ingest_url,
            encrypted_stream_key = EXCLUDED.encrypted_stream_key,
            is_enabled = TRUE
        "#,
    )
    .bind(auth.user_id)
    .bind(&platform)
    .bind(&username)
    .bind(&encrypted_access_token)
    .bind(payload.rtmp_ingest_url.trim())
    .bind(&encrypted_stream_key)
    .execute(&state.db)
    .await
    .map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
    })?;

    return Ok(Json(serde_json::json!({
        "success": true,
        "message": format!("{} destination saved successfully", platform)
    })));
}

pub async fn toggle_destination(
    auth: AuthUser,
    Path(destination_id): Path<Uuid>,
    State(state): State<AppState>,
    Json(payload): Json<ToggleDestinationRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let result = sqlx::query(
        r#"
        UPDATE connected_accounts
        SET is_enabled = $1
        WHERE id = $2 AND user_id = $3
        "#,
    )
    .bind(payload.is_enabled)
    .bind(destination_id)
    .bind(auth.user_id)
    .execute(&state.db)
    .await
    .map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
    })?;

    if result.rows_affected() == 0 {
        return Err((
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": "Destination not found" })),
        ));
    }

    return Ok(Json(serde_json::json!({
        "success": true,
        "is_enabled": payload.is_enabled
    })));
}

pub async fn delete_destination(
    auth: AuthUser,
    Path(destination_id): Path<Uuid>,
    State(state): State<AppState>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let result = sqlx::query(
        r#"
        DELETE FROM connected_accounts
        WHERE id = $1 AND user_id = $2
        "#,
    )
    .bind(destination_id)
    .bind(auth.user_id)
    .execute(&state.db)
    .await
    .map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
    })?;

    if result.rows_affected() == 0 {
        return Err((
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": "Destination not found" })),
        ));
    }

    return Ok(Json(serde_json::json!({
        "success": true,
        "message": "Destination deleted"
    })));
}
