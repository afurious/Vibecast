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
    active_relays: Arc<Mutex<HashMap<String, Vec<Child>>>>,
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
                "-f",
                "webm",
                "-i",
                "pipe:0",
                "-vf",
                "fps=30,scale=1280:720:force_original_aspect_ratio=decrease,pad=1280:720:(ow-iw)/2:(oh-ih)/2,format=yuv420p",
                "-c:v",
                "libx264",
                "-preset",
                "veryfast",
                "-tune",
                "zerolatency",
                "-profile:v",
                "main",
                "-level",
                "3.1",
                "-pix_fmt",
                "yuv420p",
                "-r",
                "30",
                "-g",
                "30",
                "-keyint_min",
                "30",
                "-sc_threshold",
                "0",
                "-b:v",
                "2500k",
                "-maxrate",
                "2500k",
                "-bufsize",
                "5000k",
                "-af",
                "aresample=async=1:first_pts=0",
                "-c:a",
                "aac",
                "-ac",
                "2",
                "-ar",
                "44100",
                "-b:a",
                "128k",
                "-metadata",
                &title_meta,
                "-metadata",
                &desc_meta,
                "-flvflags",
                "no_duration_filesize",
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
                "veryfast",
                "-tune",
                "zerolatency",
                "-profile:v",
                "main",
                "-level",
                "3.1",
                "-pix_fmt",
                "yuv420p",
                "-r",
                "30",
                "-g",
                "30",
                "-keyint_min",
                "30",
                "-sc_threshold",
                "0",
                "-b:v",
                "2500k",
                "-maxrate",
                "2500k",
                "-bufsize",
                "5000k",
                "-c:a",
                "aac",
                "-ac",
                "2",
                "-ar",
                "44100",
                "-b:a",
                "128k",
                "-metadata",
                &title_meta,
                "-metadata",
                &desc_meta,
                "-flvflags",
                "no_duration_filesize",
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

        self.stop_fanout_relay(ingest_key).await?;

        info!(
            "Spawning direct FFmpeg fan-out relays for key {} to {} destinations",
            ingest_key,
            targets.len()
        );

        let mut children: Vec<Child> = Vec::new();

        for target in targets {
            info!("Starting fan-out relay for platform {}", target.platform);
            match tokio::process::Command::new("ffmpeg")
                .args([
                    "-i",
                    local_ingest_url,
                    "-c:v",
                    "copy",
                    "-c:a",
                    "copy",
                    "-flvflags",
                    "no_duration_filesize",
                    "-f",
                    "flv",
                    &target.full_rtmp_url,
                ])
                .spawn()
            {
                Ok(child) => children.push(child),
                Err(e) => error!(
                    "Failed to spawn fan-out process for platform {}: {}",
                    target.platform, e
                ),
            }
        }

        let mut relays = self.active_relays.lock().await;
        relays.insert(ingest_key.to_string(), children);

        return Ok(());
    }

    pub async fn stop_fanout_relay(&self, ingest_key: &str) -> Result<()> {
        let mut relays = self.active_relays.lock().await;
        if let Some(children) = relays.remove(ingest_key) {
            info!("Stopping FFmpeg fan-out relays for ingest key {}", ingest_key);
            for mut child in children {
                if let Err(e) = child.kill().await {
                    error!("Error killing fan-out process: {}", e);
                }
            }
        }
        return Ok(());
    }
}
