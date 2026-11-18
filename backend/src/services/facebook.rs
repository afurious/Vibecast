// === Imports
use anyhow::{anyhow, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};

// === Data Structures
#[derive(Debug, Serialize, Deserialize)]
pub struct FacebookTokenResponse {
    pub access_token: String,
    pub token_type: Option<String>,
    pub expires_in: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
struct FacebookUserResponse {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
struct FacebookLiveVideoResponse {
    pub id: String,
    pub stream_url: Option<String>,
    pub secure_stream_url: Option<String>,
}

#[derive(Clone)]
pub struct FacebookService {
    client: Client,
    app_id: String,
    app_secret: String,
    redirect_uri: String,
}

// === Facebook Service Implementation
impl FacebookService {
    pub fn new(
        app_id: String,
        app_secret: String,
        redirect_uri: String,
    ) -> FacebookService {
        return FacebookService {
            client: Client::new(),
            app_id,
            app_secret,
            redirect_uri,
        };
    }

    pub fn is_configured(&self) -> bool {
        return !self.app_id.trim().is_empty() && !self.app_id.starts_with("your_");
    }

    pub fn get_authorization_url(&self, state: &str) -> String {
        return format!(
            "https://www.facebook.com/v19.0/dialog/oauth?client_id={}&redirect_uri={}&scope=publish_video,pages_manage_posts,pages_show_list&state={}",
            self.app_id, self.redirect_uri, state
        );
    }

    pub async fn exchange_code_for_token(&self, code: &str) -> Result<FacebookTokenResponse> {
        let url = format!(
            "https://graph.facebook.com/v19.0/oauth/access_token?client_id={}&redirect_uri={}&client_secret={}&code={}",
            self.app_id, self.redirect_uri, self.app_secret, code
        );

        let res = self.client.get(&url).send().await?;

        if !res.status().is_success() {
            let error_text = res.text().await?;
            return Err(anyhow!("Facebook token exchange failed: {}", error_text));
        }

        let token_data = res.json::<FacebookTokenResponse>().await?;
        return Ok(token_data);
    }

    pub async fn fetch_user_profile(&self, access_token: &str) -> Result<String> {
        let res = self
            .client
            .get("https://graph.facebook.com/v19.0/me?fields=id,name")
            .bearer_auth(access_token)
            .send()
            .await?;

        if !res.status().is_success() {
            let error_text = res.text().await?;
            return Err(anyhow!("Facebook user lookup failed: {}", error_text));
        }

        let user_data = res.json::<FacebookUserResponse>().await?;
        return Ok(user_data.name);
    }

    pub async fn create_live_stream_endpoint(
        &self,
        access_token: &str,
        title: &str,
        description: &str,
    ) -> Result<(String, String)> {
        let params = [
            ("status", "LIVE_NOW"),
            ("title", title),
            ("description", description),
        ];

        let res = self
            .client
            .post("https://graph.facebook.com/v19.0/me/live_videos")
            .bearer_auth(access_token)
            .form(&params)
            .send()
            .await?;

        if !res.status().is_success() {
            let error_text = res.text().await?;
            return Err(anyhow!("Facebook live_video creation failed: {}", error_text));
        }

        let video = res.json::<FacebookLiveVideoResponse>().await?;
        let full_url = video
            .secure_stream_url
            .or(video.stream_url)
            .ok_or_else(|| anyhow!("No stream URL returned by Facebook"))?;

        // Facebook secure_stream_url format: rtmps://live-api-s.facebook.com:443/rtmp/{stream-key}
        if let Some(idx) = full_url.rfind('/') {
            let ingest_url = full_url[..idx].to_string();
            let stream_key = full_url[idx + 1..].to_string();
            return Ok((ingest_url, stream_key));
        }

        return Ok((full_url, "".to_string()));
    }
}
