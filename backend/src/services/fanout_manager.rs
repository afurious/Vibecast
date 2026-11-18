// === Imports
use anyhow::Result;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::process::Child;
use tokio::sync::Mutex;
use tracing::{error, info};

// === Data Structures
#[derive(Clone, Debug)]
pub struct DestinationTarget {
    pub platform: String,
    pub full_rtmp_url: String,
}

#[derive(Clone)]
pub struct FanoutManager {
    active_relays: Arc<Mutex<HashMap<String, Child>>>,
}

// === Fanout Manager Implementation
impl FanoutManager {
    pub fn new() -> FanoutManager {
        return FanoutManager {
            active_relays: Arc::new(Mutex::new(HashMap::new())),
        };
    }

    pub async fn start_fanout_relay(
        &self,
        ingest_key: &str,
        local_ingest_url: &str,
        targets: Vec<DestinationTarget>,
    ) -> Result<()> {
        if targets.is_empty() {
            info!("No enabled destinations for ingest key: {}", ingest_key);
            return Ok(());
        }

        let tee_outputs: Vec<String> = targets
            .iter()
            .map(|t| format!("[f=flv:onfail=ignore]{}", t.full_rtmp_url))
            .collect();

        let pipe_string = tee_outputs.join("|");
        info!(
            "Spawning FFmpeg fan-out for key {} to {} destinations",
            ingest_key,
            targets.len()
        );

        let child = tokio::process::Command::new("ffmpeg")
            .args([
                "-i",
                local_ingest_url,
                "-c",
                "copy",
                "-map",
                "0",
                "-f",
                "tee",
                &pipe_string,
            ])
            .spawn()?;

        let mut relays = self.active_relays.lock().await;
        if let Some(mut old_child) = relays.insert(ingest_key.to_string(), child) {
            let _ = old_child.kill().await;
        }

        return Ok(());
    }

    pub async fn stop_fanout_relay(&self, ingest_key: &str) -> Result<()> {
        let mut relays = self.active_relays.lock().await;
        if let Some(mut child) = relays.remove(ingest_key) {
            info!("Stopping FFmpeg fan-out for ingest key {}", ingest_key);
            if let Err(e) = child.kill().await {
                error!("Error killing fan-out process: {}", e);
            }
        }
        return Ok(());
    }
}
