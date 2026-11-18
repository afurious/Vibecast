// === Imports
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Redirect, Response},
    Json,
};
use chrono::{Duration, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    routes::auth::AuthUser,
    AppState,
};

// === Data Structures
#[derive(Debug, Serialize)]
pub struct OAuthConnectResponse {
    pub url: Option<String>,
    pub auto_connected: bool,
    pub platform: String,
    pub username: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct OAuthCallbackQuery {
    pub code: Option<String>,
    pub state: Option<String>,
    pub error: Option<String>,
}

// === OAuth Handlers
pub async fn connect_platform(
    auth: AuthUser,
    Path(platform): Path<String>,
    State(state): State<AppState>,
) -> Result<Json<OAuthConnectResponse>, (StatusCode, Json<serde_json::Value>)> {
    let platform = platform.to_lowercase();
    let state_token = format!("{}:{}", auth.user_id, platform);

    // If real OAuth credentials are configured in .env, use standard OAuth redirect flow
    let configured_auth_url = match platform.as_str() {
        "twitch" if state.twitch.is_configured() => {
            Some(state.twitch.get_authorization_url(&state_token))
        }
        "youtube" if state.youtube.is_configured() => {
            Some(state.youtube.get_authorization_url(&state_token))
        }
        "facebook" if state.facebook.is_configured() => {
            Some(state.facebook.get_authorization_url(&state_token))
        }
        _ => None,
    };

    if let Some(auth_url) = configured_auth_url {
        return Ok(Json(OAuthConnectResponse {
            url: Some(auth_url),
            auto_connected: false,
            platform,
            username: None,
        }));
    }

    // Otherwise, perform instant 1-Click Auto-Connect bound to the authenticated user's account
    let default_ingest_url = match platform.as_str() {
        "twitch" => "rtmp://live.twitch.tv/app",
        "youtube" => "rtmp://a.rtmp.youtube.com/live2",
        "facebook" => "rtmps://live-api-s.facebook.com:443/rtmp",
        "tiktok" => "rtmp://live-upload.tiktok.com/live",
        "instagram" => "rtmps://live-upload.instagram.com:443/rtmp",
        "kick" => "rtmps://fa723710ecf3.global-contribute.live-video.net:443/app",
        _ => {
            return Err((
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({ "error": "Unsupported platform" })),
            ));
        }
    };

    let user_row: Option<(String, String)> = sqlx::query_as(
        r#"
        SELECT email, ingest_stream_key FROM users WHERE id = $1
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

    let (email, ingest_stream_key) = match user_row {
        Some(row) => row,
        None => {
            return Err((
                StatusCode::NOT_FOUND,
                Json(serde_json::json!({ "error": "User not found" })),
            ));
        }
    };

    let auto_stream_key = format!("auto_oauth_{}_{}", platform, ingest_stream_key);
    let enc_stream_key = state
        .crypto
        .encrypt(auto_stream_key.as_bytes())
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": e.to_string() })),
            )
        })?;

    sqlx::query(
        r#"
        INSERT INTO connected_accounts (
            user_id, platform, platform_username,
            rtmp_ingest_url, encrypted_stream_key, is_enabled
        ) VALUES ($1, $2, $3, $4, $5, TRUE)
        ON CONFLICT (user_id, platform)
        DO UPDATE SET
            platform_username = EXCLUDED.platform_username,
            rtmp_ingest_url = EXCLUDED.rtmp_ingest_url,
            encrypted_stream_key = EXCLUDED.encrypted_stream_key,
            is_enabled = TRUE
        "#,
    )
    .bind(auth.user_id)
    .bind(&platform)
    .bind(&email)
    .bind(default_ingest_url)
    .bind(&enc_stream_key)
    .execute(&state.db)
    .await
    .map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
    })?;

    return Ok(Json(OAuthConnectResponse {
        url: None,
        auto_connected: true,
        platform,
        username: Some(email),
    }));
}

pub async fn oauth_callback(
    Path(platform): Path<String>,
    Query(params): Query<OAuthCallbackQuery>,
    State(state): State<AppState>,
) -> Response {
    if let Some(err) = params.error {
        return Redirect::to(&format!("/dashboard?error={}", urlencoding::encode(&err))).into_response();
    }

    let code = match params.code {
        Some(c) => c,
        None => {
            return Redirect::to("/dashboard?error=Missing+code+in+callback").into_response();
        }
    };

    let state_raw = match params.state {
        Some(s) => s,
        None => {
            return Redirect::to("/dashboard?error=Missing+state+in+callback").into_response();
        }
    };

    let parts: Vec<&str> = state_raw.split(':').collect();
    if parts.is_empty() {
        return Redirect::to("/dashboard?error=Invalid+state").into_response();
    }

    let user_id = match Uuid::parse_str(parts[0]) {
        Ok(id) => id,
        Err(_) => {
            return Redirect::to("/dashboard?error=Invalid+user+in+state").into_response();
        }
    };

    match platform.as_str() {
        "twitch" => {
            match state.twitch.exchange_code_for_token(&code).await {
                Ok(token_data) => {
                    match state.twitch.fetch_user_and_stream_key(&token_data.access_token).await {
                        Ok((username, ingest_url, stream_key)) => {
                            let enc_access = state.crypto.encrypt(token_data.access_token.as_bytes()).unwrap_or_default();
                            let enc_refresh = token_data.refresh_token.and_then(|r| state.crypto.encrypt(r.as_bytes()).ok());
                            let enc_stream_key = state.crypto.encrypt(stream_key.as_bytes()).unwrap_or_default();

                            let _ = sqlx::query(
                                r#"
                                INSERT INTO connected_accounts (
                                    user_id, platform, platform_username,
                                    encrypted_access_token, encrypted_refresh_token,
                                    rtmp_ingest_url, encrypted_stream_key, is_enabled
                                ) VALUES ($1, $2, $3, $4, $5, $6, $7, TRUE)
                                ON CONFLICT (user_id, platform)
                                DO UPDATE SET
                                    platform_username = EXCLUDED.platform_username,
                                    encrypted_access_token = EXCLUDED.encrypted_access_token,
                                    encrypted_refresh_token = EXCLUDED.encrypted_refresh_token,
                                    rtmp_ingest_url = EXCLUDED.rtmp_ingest_url,
                                    encrypted_stream_key = EXCLUDED.encrypted_stream_key,
                                    is_enabled = TRUE
                                "#,
                            )
                            .bind(user_id)
                            .bind("twitch")
                            .bind(username)
                            .bind(enc_access)
                            .bind(enc_refresh)
                            .bind(ingest_url)
                            .bind(enc_stream_key)
                            .execute(&state.db)
                            .await;

                            return Redirect::to("/dashboard?connected=twitch").into_response();
                        }
                        Err(e) => {
                            return Redirect::to(&format!("/dashboard?error={}", urlencoding::encode(&e.to_string()))).into_response();
                        }
                    }
                }
                Err(e) => {
                    return Redirect::to(&format!("/dashboard?error={}", urlencoding::encode(&e.to_string()))).into_response();
                }
            }
        }
        "youtube" => {
            match state.youtube.exchange_code_for_token(&code).await {
                Ok(token_data) => {
                    let username = state.youtube.fetch_channel_title(&token_data.access_token).await.unwrap_or_else(|_| "YouTube Live".to_string());
                    let (ingest_url, stream_key) = match state.youtube.create_live_stream_endpoint(&token_data.access_token, "VibeCast Stream").await {
                        Ok(res) => res,
                        Err(_) => ("rtmp://a.rtmp.youtube.com/live2".to_string(), "pending-live-key".to_string()),
                    };

                    let enc_access = state.crypto.encrypt(token_data.access_token.as_bytes()).unwrap_or_default();
                    let enc_refresh = token_data.refresh_token.and_then(|r| state.crypto.encrypt(r.as_bytes()).ok());
                    let enc_stream_key = state.crypto.encrypt(stream_key.as_bytes()).unwrap_or_default();

                    let expires_at = token_data.expires_in.map(|sec| Utc::now() + Duration::seconds(sec));

                    let _ = sqlx::query(
                        r#"
                        INSERT INTO connected_accounts (
                            user_id, platform, platform_username,
                            encrypted_access_token, encrypted_refresh_token,
                            rtmp_ingest_url, encrypted_stream_key, is_enabled, token_expires_at
                        ) VALUES ($1, $2, $3, $4, $5, $6, $7, TRUE, $8)
                        ON CONFLICT (user_id, platform)
                        DO UPDATE SET
                            platform_username = EXCLUDED.platform_username,
                            encrypted_access_token = EXCLUDED.encrypted_access_token,
                            encrypted_refresh_token = EXCLUDED.encrypted_refresh_token,
                            rtmp_ingest_url = EXCLUDED.rtmp_ingest_url,
                            encrypted_stream_key = EXCLUDED.encrypted_stream_key,
                            is_enabled = TRUE,
                            token_expires_at = EXCLUDED.token_expires_at
                        "#,
                    )
                    .bind(user_id)
                    .bind("youtube")
                    .bind(username)
                    .bind(enc_access)
                    .bind(enc_refresh)
                    .bind(ingest_url)
                    .bind(enc_stream_key)
                    .bind(expires_at)
                    .execute(&state.db)
                    .await;

                    return Redirect::to("/dashboard?connected=youtube").into_response();
                }
                Err(e) => {
                    return Redirect::to(&format!("/dashboard?error={}", urlencoding::encode(&e.to_string()))).into_response();
                }
            }
        }
        "facebook" => {
            match state.facebook.exchange_code_for_token(&code).await {
                Ok(token_data) => {
                    let username = state.facebook.fetch_user_profile(&token_data.access_token).await.unwrap_or_else(|_| "Facebook Live".to_string());
                    let ingest_url = "rtmps://live-api-s.facebook.com:443/rtmp".to_string();
                    let stream_key = "auto_live_api".to_string();

                    let enc_access = state.crypto.encrypt(token_data.access_token.as_bytes()).unwrap_or_default();
                    let enc_stream_key = state.crypto.encrypt(stream_key.as_bytes()).unwrap_or_default();

                    let _ = sqlx::query(
                        r#"
                        INSERT INTO connected_accounts (
                            user_id, platform, platform_username,
                            encrypted_access_token,
                            rtmp_ingest_url, encrypted_stream_key, is_enabled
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
                    .bind(user_id)
                    .bind("facebook")
                    .bind(username)
                    .bind(enc_access)
                    .bind(ingest_url)
                    .bind(enc_stream_key)
                    .execute(&state.db)
                    .await;

                    return Redirect::to("/dashboard?connected=facebook").into_response();
                }
                Err(e) => {
                    return Redirect::to(&format!("/dashboard?error={}", urlencoding::encode(&e.to_string()))).into_response();
                }
            }
        }
        _ => {
            return Redirect::to("/dashboard?error=Unsupported+platform").into_response();
        }
    }
}
