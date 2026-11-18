// === Imports
use anyhow::{anyhow, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::RwLock;

// === Data Structures
#[derive(Debug, Serialize, Deserialize)]
pub struct GoogleTokenResponse {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_in: Option<i64>,
    pub token_type: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct YouTubeChannelSnippet {
    pub title: String,
}

#[derive(Debug, Deserialize)]
pub struct YouTubeChannelItem {
    pub snippet: YouTubeChannelSnippet,
}

#[derive(Debug, Deserialize)]
pub struct YouTubeChannelListResponse {
    pub items: Option<Vec<YouTubeChannelItem>>,
}

#[derive(Debug, Serialize)]
struct CdnSettings {
    #[serde(rename = "frameRate")]
    pub frame_rate: String,
    #[serde(rename = "ingestionType")]
    pub ingestion_type: String,
    pub resolution: String,
}

#[derive(Debug, Serialize)]
struct LiveStreamSnippet {
    pub title: String,
}

#[derive(Debug, Serialize)]
struct CreateLiveStreamRequest {
    pub snippet: LiveStreamSnippet,
    #[serde(rename = "cdn")]
    pub cdn: CdnSettings,
}

#[derive(Debug, Deserialize)]
struct IngestionInfo {
    #[serde(rename = "ingestionAddress")]
    pub ingestion_address: String,
    #[serde(rename = "streamName")]
    pub stream_name: String,
}

#[derive(Debug, Deserialize)]
struct LiveStreamCdnResponse {
    #[serde(rename = "ingestionInfo")]
    pub ingestion_info: IngestionInfo,
}

#[derive(Debug, Deserialize)]
struct CreateLiveStreamResponse {
    pub cdn: LiveStreamCdnResponse,
}

#[derive(Clone, Debug)]
struct OAuthCreds {
    client_id: String,
    client_secret: String,
    redirect_uri: String,
}

#[derive(Clone)]
pub struct YouTubeService {
    client: Client,
    creds: Arc<RwLock<OAuthCreds>>,
}

// === YouTube Service Implementation
impl YouTubeService {
    pub fn new(
        client_id: String,
        client_secret: String,
        redirect_uri: String,
    ) -> YouTubeService {
        return YouTubeService {
            client: Client::new(),
            creds: Arc::new(RwLock::new(OAuthCreds {
                client_id,
                client_secret,
                redirect_uri,
            })),
        };
    }

    pub async fn update_credentials(
        &self,
        client_id: String,
        client_secret: String,
        redirect_uri: Option<String>,
    ) {
        let mut c = self.creds.write().await;
        c.client_id = client_id.trim().to_string();
        c.client_secret = client_secret.trim().to_string();
        if let Some(uri) = redirect_uri.filter(|u| !u.trim().is_empty()) {
            c.redirect_uri = uri.trim().to_string();
        }
    }

    pub async fn is_configured(&self) -> bool {
        let c = self.creds.read().await;
        return !c.client_id.trim().is_empty()
            && !c.client_id.starts_with("your_")
            && !c.client_secret.trim().is_empty()
            && !c.client_secret.starts_with("your_");
    }

    pub async fn get_authorization_url(&self, state: &str) -> String {
        let c = self.creds.read().await;
        return format!(
            "https://accounts.google.com/o/oauth2/v2/auth?client_id={}&redirect_uri={}&response_type=code&scope=https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fyoutube.force-ssl&access_type=offline&prompt=consent&state={}",
            urlencoding::encode(&c.client_id),
            urlencoding::encode(&c.redirect_uri),
            urlencoding::encode(state)
        );
    }

    pub async fn exchange_code_for_token(&self, code: &str) -> Result<GoogleTokenResponse> {
        let c = self.creds.read().await.clone();
        let params = [
            ("client_id", c.client_id.as_str()),
            ("client_secret", c.client_secret.as_str()),
            ("code", code),
            ("grant_type", "authorization_code"),
            ("redirect_uri", c.redirect_uri.as_str()),
        ];

        let res = self
            .client
            .post("https://oauth2.googleapis.com/token")
            .form(&params)
            .send()
            .await?;

        if !res.status().is_success() {
            let error_text = res.text().await?;
            return Err(anyhow!("Google token exchange failed: {}", error_text));
        }

        let token_data = res.json::<GoogleTokenResponse>().await?;
        return Ok(token_data);
    }

    pub async fn refresh_access_token(&self, refresh_token: &str) -> Result<GoogleTokenResponse> {
        let c = self.creds.read().await.clone();
        let params = [
            ("client_id", c.client_id.as_str()),
            ("client_secret", c.client_secret.as_str()),
            ("refresh_token", refresh_token),
            ("grant_type", "refresh_token"),
        ];

        let res = self
            .client
            .post("https://oauth2.googleapis.com/token")
            .form(&params)
            .send()
            .await?;

        if !res.status().is_success() {
            let error_text = res.text().await?;
            return Err(anyhow!("Google token refresh failed: {}", error_text));
        }

        let token_data = res.json::<GoogleTokenResponse>().await?;
        return Ok(token_data);
    }

    pub async fn fetch_channel_title(&self, access_token: &str) -> Result<String> {
        let res = self
            .client
            .get("https://www.googleapis.com/youtube/v3/channels?part=snippet&mine=true")
            .bearer_auth(access_token)
            .send()
            .await?;

        if !res.status().is_success() {
            let error_text = res.text().await?;
            return Err(anyhow!("YouTube channel lookup failed: {}", error_text));
        }

        let channel_data = res.json::<YouTubeChannelListResponse>().await?;
        let title = channel_data
            .items
            .and_then(|items| items.into_iter().next())
            .map(|item| item.snippet.title)
            .unwrap_or_else(|| "YouTube Channel".to_string());

        return Ok(title);
    }

    pub async fn create_live_stream_endpoint(
        &self,
        access_token: &str,
        stream_title: &str,
    ) -> Result<(String, String)> {
        let body = CreateLiveStreamRequest {
            snippet: LiveStreamSnippet {
                title: stream_title.to_string(),
            },
            cdn: CdnSettings {
                frame_rate: "variable".to_string(),
                ingestion_type: "rtmp".to_string(),
                resolution: "variable".to_string(),
            },
        };

        let res = self
            .client
            .post("https://www.googleapis.com/youtube/v3/liveStreams?part=snippet,cdn")
            .bearer_auth(access_token)
            .json(&body)
            .send()
            .await?;

        if !res.status().is_success() {
            let error_text = res.text().await?;
            return Err(anyhow!("YouTube liveStream creation failed: {}", error_text));
        }

        let created_stream = res.json::<CreateLiveStreamResponse>().await?;
        let ingest_url = created_stream.cdn.ingestion_info.ingestion_address;
        let stream_key = created_stream.cdn.ingestion_info.stream_name;

        return Ok((ingest_url, stream_key));
    }
}
