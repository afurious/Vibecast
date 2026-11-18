// === Imports
use anyhow::{anyhow, Result};
use std::collections::HashMap;
use std::process::Stdio;
use std::sync::Arc;
use tokio::io::AsyncWriteExt;
use tokio::process::{Child, ChildStdin};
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
    active_sources: Arc<Mutex<HashMap<String, (Child, Option<ChildStdin>)>>>,
    stream_metadata: Arc<Mutex<HashMap<String, (String, String)>>>,
}

// === Fanout Manager Implementation
impl FanoutManager {
    pub fn new() -> FanoutManager {
        return FanoutManager {
            active_relays: Arc::new(Mutex::new(HashMap::new())),
            active_sources: Arc::new(Mutex::new(HashMap::new())),
            stream_metadata: Arc::new(Mutex::new(HashMap::new())),
        };
    }

    pub async fn set_stream_metadata(
        &self,
        ingest_key: &str,
        title: String,
        description: String,
    ) {
        let mut meta = self.stream_metadata.lock().await;
        meta.insert(ingest_key.to_string(), (title, description));
    }

    pub async fn get_stream_metadata(&self, ingest_key: &str) -> Option<(String, String)> {
        let meta = self.stream_metadata.lock().await;
        return meta.get(ingest_key).cloned();
    }

    pub async fn start_browser_ingest(
        &self,
        ingest_key: &str,
        local_ingest_url: &str,
        title: &str,
        description: &str,
    ) -> Result<()> {
        self.stop_source_ingest(ingest_key).await?;
        self.set_stream_metadata(ingest_key, title.to_string(), description.to_string())
            .await;

        let title_meta = format!("title={}", title);
        let desc_meta = format!("comment={}", description);

        info!("Starting browser WebM -> RTMP ingest for key {}", ingest_key);
        let mut child = tokio::process::Command::new("ffmpeg")
            .args([
                "-fflags",
                "+genpts+igndts",
                "-f",
                "webm",
                "-i",
                "pipe:0",
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                "-tune",
                "zerolatency",
                "-pix_fmt",
                "yuv420p",
                "-g",
                "60",
                "-b:v",
                "2500k",
                "-c:a",
                "aac",
                "-ar",
                "44100",
                "-b:a",
                "128k",
                "-metadata",
                &title_meta,
                "-metadata",
                &desc_meta,
                "-f",
                "flv",
                local_ingest_url,
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;

        let stdin = child.stdin.take();
        let mut sources = self.active_sources.lock().await;
        sources.insert(ingest_key.to_string(), (child, stdin));
        return Ok(());
    }

    pub async fn write_browser_chunk(&self, ingest_key: &str, chunk: &[u8]) -> Result<()> {
        let mut sources = self.active_sources.lock().await;
        if let Some((_, Some(stdin))) = sources.get_mut(ingest_key) {
            stdin.write_all(chunk).await?;
            stdin.flush().await?;
            return Ok(());
        }
        return Err(anyhow!("No active browser ingest session for key {}", ingest_key));
    }

    pub async fn start_test_ingest(
        &self,
        ingest_key: &str,
        local_ingest_url: &str,
        title: &str,
        description: &str,
    ) -> Result<()> {
        self.stop_source_ingest(ingest_key).await?;
        self.set_stream_metadata(ingest_key, title.to_string(), description.to_string())
            .await;

        let title_meta = format!("title={}", title);
        let desc_meta = format!("comment={}", description);

        info!("Starting 720p live test pattern stream for key {}", ingest_key);
        let child = tokio::process::Command::new("ffmpeg")
            .args([
                "-re",
                "-f",
                "lavfi",
                "-i",
                "testsrc=size=1280x720:rate=30",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:sample_rate=44100",
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                "-tune",
                "zerolatency",
                "-pix_fmt",
                "yuv420p",
                "-g",
                "60",
                "-b:v",
                "2500k",
                "-c:a",
                "aac",
                "-ar",
                "44100",
                "-b:a",
                "128k",
                "-metadata",
                &title_meta,
                "-metadata",
                &desc_meta,
                "-f",
                "flv",
                local_ingest_url,
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;

        let mut sources = self.active_sources.lock().await;
        sources.insert(ingest_key.to_string(), (child, None));
        return Ok(());
    }

    pub async fn stop_source_ingest(&self, ingest_key: &str) -> Result<()> {
        let mut sources = self.active_sources.lock().await;
        if let Some((mut child, stdin)) = sources.remove(ingest_key) {
            drop(stdin);
            info!("Stopping source ingest FFmpeg for key {}", ingest_key);
            let _ = child.kill().await;
        }
        return Ok(());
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
                "-flags",
                "+global_header",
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
