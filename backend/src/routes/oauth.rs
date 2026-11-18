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
    pub needs_oauth_setup: bool,
    pub platform: String,
}

#[derive(Debug, Deserialize)]
pub struct ConfigureOAuthRequest {
    pub client_id: String,
    pub client_secret: String,
    pub redirect_uri: Option<String>,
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

    let configured_auth_url = match platform.as_str() {
        "twitch" => {
            if state.twitch.is_configured().await {
                Some(state.twitch.get_authorization_url(&state_token).await)
            } else {
                None
            }
        }
        "youtube" => {
            if state.youtube.is_configured().await {
                Some(state.youtube.get_authorization_url(&state_token).await)
            } else {
                None
            }
        }
        "facebook" => {
            if state.facebook.is_configured().await {
                Some(state.facebook.get_authorization_url(&state_token).await)
            } else {
                None
            }
        }
        _ => {
            return Err((
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({ "error": "Unsupported OAuth platform" })),
            ));
        }
    };

    if let Some(auth_url) = configured_auth_url {
        return Ok(Json(OAuthConnectResponse {
            url: Some(auth_url),
            needs_oauth_setup: false,
            platform,
        }));
    }

    return Ok(Json(OAuthConnectResponse {
        url: None,
        needs_oauth_setup: true,
        platform,
    }));
}

pub async fn configure_oauth_platform(
    auth: AuthUser,
    Path(platform): Path<String>,
    State(state): State<AppState>,
    Json(payload): Json<ConfigureOAuthRequest>,
) -> Result<Json<OAuthConnectResponse>, (StatusCode, Json<serde_json::Value>)> {
    let platform = platform.to_lowercase();
    let client_id = payload.client_id.trim().to_string();
    let client_secret = payload.client_secret.trim().to_string();

    if client_id.is_empty() || client_secret.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Both Client ID and Client Secret are required" })),
        ));
    }

    let state_token = format!("{}:{}", auth.user_id, platform);

    let auth_url = match platform.as_str() {
        "twitch" => {
            state
                .twitch
                .update_credentials(client_id, client_secret, payload.redirect_uri)
                .await;
            state.twitch.get_authorization_url(&state_token).await
        }
        "youtube" => {
            state
                .youtube
                .update_credentials(client_id, client_secret, payload.redirect_uri)
                .await;
            state.youtube.get_authorization_url(&state_token).await
        }
        "facebook" => {
            state
                .facebook
                .update_credentials(client_id, client_secret, payload.redirect_uri)
                .await;
            state.facebook.get_authorization_url(&state_token).await
        }
        _ => {
            return Err((
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({ "error": "Unsupported OAuth platform" })),
            ));
        }
    };

    return Ok(Json(OAuthConnectResponse {
        url: Some(auth_url),
        needs_oauth_setup: false,
        platform,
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
