// === Imports
use anyhow::{anyhow, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};

// === Data Structures
#[derive(Debug, Serialize, Deserialize)]
pub struct TwitchTokenResponse {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_in: Option<i64>,
    pub scope: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
struct TwitchUserItem {
    pub id: String,
    pub login: String,
}

#[derive(Debug, Deserialize)]
struct TwitchUsersResponse {
    pub data: Vec<TwitchUserItem>,
}

#[derive(Debug, Deserialize)]
struct TwitchStreamKeyItem {
    pub stream_key: String,
}

#[derive(Debug, Deserialize)]
struct TwitchStreamKeyResponse {
    pub data: Vec<TwitchStreamKeyItem>,
}

#[derive(Clone)]
pub struct TwitchService {
    client: Client,
    client_id: String,
    client_secret: String,
    redirect_uri: String,
}

// === Twitch Service Implementation
impl TwitchService {
    pub fn new(
        client_id: String,
        client_secret: String,
        redirect_uri: String,
    ) -> TwitchService {
        return TwitchService {
            client: Client::new(),
            client_id,
            client_secret,
            redirect_uri,
        };
    }

    pub fn is_configured(&self) -> bool {
        return !self.client_id.trim().is_empty() && !self.client_id.starts_with("your_");
    }

    pub fn get_authorization_url(&self, state: &str) -> String {
        return format!(
            "https://id.twitch.tv/oauth2/authorize?client_id={}&redirect_uri={}&response_type=code&scope=channel%3Aread%3Astream_key+channel%3Amanage%3Abroadcast&state={}",
            self.client_id, self.redirect_uri, state
        );
    }

    pub async fn exchange_code_for_token(&self, code: &str) -> Result<TwitchTokenResponse> {
        let params = [
            ("client_id", self.client_id.as_str()),
            ("client_secret", self.client_secret.as_str()),
            ("code", code),
            ("grant_type", "authorization_code"),
            ("redirect_uri", self.redirect_uri.as_str()),
        ];

        let res = self
            .client
            .post("https://id.twitch.tv/oauth2/token")
            .form(&params)
            .send()
            .await?;

        if !res.status().is_success() {
            let error_text = res.text().await?;
            return Err(anyhow!("Twitch token exchange failed: {}", error_text));
        }

        let token_data = res.json::<TwitchTokenResponse>().await?;
        return Ok(token_data);
    }

    pub async fn fetch_user_and_stream_key(
        &self,
        access_token: &str,
    ) -> Result<(String, String, String)> {
        // Fetch authenticated broadcaster info
        let users_res = self
            .client
            .get("https://api.twitch.tv/helix/users")
            .header("Client-Id", &self.client_id)
            .bearer_auth(access_token)
            .send()
            .await?;

        if !users_res.status().is_success() {
            let error_text = users_res.text().await?;
            return Err(anyhow!("Twitch user profile lookup failed: {}", error_text));
        }

        let users_data = users_res.json::<TwitchUsersResponse>().await?;
        let user = users_data
            .data
            .into_iter()
            .next()
            .ok_or_else(|| anyhow!("No user data found in Twitch response"))?;

        // Fetch stream key for user
        let key_res = self
            .client
            .get("https://api.twitch.tv/helix/streams/key")
            .query(&[("broadcaster_id", &user.id)])
            .header("Client-Id", &self.client_id)
            .bearer_auth(access_token)
            .send()
            .await?;

        if !key_res.status().is_success() {
            let error_text = key_res.text().await?;
            return Err(anyhow!("Twitch stream key lookup failed: {}", error_text));
        }

        let key_data = key_res.json::<TwitchStreamKeyResponse>().await?;
        let stream_key = key_data
            .data
            .into_iter()
            .next()
            .map(|item| item.stream_key)
            .ok_or_else(|| anyhow!("No stream key returned by Twitch"))?;

        let ingest_url = "rtmp://live.twitch.tv/app".to_string();
        return Ok((user.login, ingest_url, stream_key));
    }
}
