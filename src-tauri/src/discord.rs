use crate::models::Track;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UnixStream;
use tokio::sync::Mutex;

const OP_HANDSHAKE: u32 = 0;
const OP_FRAME: u32 = 1;

pub struct DiscordRpc {
    conn: Mutex<Option<UnixStream>>,
    last_app_id: Mutex<String>,
}

impl DiscordRpc {
    pub fn new() -> Self {
        Self {
            conn: Mutex::new(None),
            last_app_id: Mutex::new(String::new()),
        }
    }

    fn candidate_sockets() -> Vec<PathBuf> {
        let mut bases = Vec::new();
        if let Ok(xdg) = std::env::var("XDG_RUNTIME_DIR") {
            bases.push(PathBuf::from(&xdg));
            bases.push(PathBuf::from(&xdg).join("app/com.discordapp.Discord"));
            bases.push(PathBuf::from(&xdg).join("app/dev.vencord.Vesktop"));
            bases.push(PathBuf::from(&xdg).join("snap.discord"));
        }
        bases.push(PathBuf::from("/tmp"));

        let mut sockets = Vec::new();
        for base in bases {
            for i in 0..10 {
                sockets.push(base.join(format!("discord-ipc-{i}")));
            }
        }
        sockets
    }

    async fn send_packet(stream: &mut UnixStream, opcode: u32, payload: &Value) -> Result<(), String> {
        let body = serde_json::to_vec(payload).map_err(|e| e.to_string())?;
        let mut header = [0u8; 8];
        header[0..4].copy_from_slice(&opcode.to_le_bytes());
        header[4..8].copy_from_slice(&(body.len() as u32).to_le_bytes());
        stream.write_all(&header).await.map_err(|e| e.to_string())?;
        stream.write_all(&body).await.map_err(|e| e.to_string())?;
        stream.flush().await.map_err(|e| e.to_string())?;
        Ok(())
    }

    async fn read_packet(stream: &mut UnixStream) -> Result<Value, String> {
        let mut header = [0u8; 8];
        stream.read_exact(&mut header).await.map_err(|e| e.to_string())?;
        let len = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
        if len > 1024 * 1024 {
            return Err("Discord IPC frame too large".into());
        }
        let mut buf = vec![0u8; len];
        stream.read_exact(&mut buf).await.map_err(|e| e.to_string())?;
        serde_json::from_slice(&buf).map_err(|e| e.to_string())
    }

    async fn ensure_connected(&self, app_id: &str) -> Result<(), String> {
        let mut guard = self.conn.lock().await;
        let mut last_id = self.last_app_id.lock().await;
        if guard.is_some() && *last_id == app_id {
            return Ok(());
        }
        *guard = None;

        for sock in Self::candidate_sockets() {
            if !sock.exists() {
                continue;
            }
            if let Ok(mut stream) = UnixStream::connect(&sock).await {
                let handshake = json!({ "v": 1, "client_id": app_id });
                if Self::send_packet(&mut stream, OP_HANDSHAKE, &handshake).await.is_ok() {
                    let _ = tokio::time::timeout(
                        std::time::Duration::from_secs(2),
                        Self::read_packet(&mut stream),
                    )
                    .await;
                    *guard = Some(stream);
                    *last_id = app_id.to_string();
                    return Ok(());
                }
            }
        }
        Err("Discord desktop client IPC socket not found".into())
    }

    pub async fn update_presence(
        &self,
        enabled: bool,
        app_id: &str,
        track: Option<&Track>,
        is_playing: bool,
        position_secs: f64,
        duration_secs: f64,
    ) {
        if !enabled || app_id.trim().is_empty() || track.is_none() {
            self.clear().await;
            return;
        }
        let track = track.unwrap();
        if self.ensure_connected(app_id.trim()).await.is_err() {
            return;
        }

        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);

        let mut activity = json!({
            "type": 2, // Listening
            "details": truncate(&track.title, 128),
            "state": truncate(
                &if let Some(ref alb) = track.album {
                    format!("{} · {}", track.artist, alb)
                } else {
                    track.artist.clone()
                },
                128
            ),
            "assets": {
                "large_image": track.thumbnail_url.clone().unwrap_or_else(|| "mochy".into()),
                "large_text": truncate(track.album.as_deref().unwrap_or("Mochy Linux"), 128),
            },
            "instance": false,
        });

        if is_playing && duration_secs > 1.0 {
            let start = now_ms - (position_secs.max(0.0) * 1000.0) as i64;
            let end = start + (duration_secs * 1000.0) as i64;
            activity["timestamps"] = json!({ "start": start, "end": end });
        }

        let nonce = format!("mochy-{now_ms}");
        let frame = json!({
            "cmd": "SET_ACTIVITY",
            "args": {
                "pid": std::process::id(),
                "activity": activity,
            },
            "nonce": nonce,
        });

        let mut guard = self.conn.lock().await;
        if let Some(ref mut stream) = *guard {
            if Self::send_packet(stream, OP_FRAME, &frame).await.is_err() {
                *guard = None;
            }
        }
    }

    pub async fn clear(&self) {
        let mut guard = self.conn.lock().await;
        if let Some(ref mut stream) = *guard {
            let frame = json!({
                "cmd": "SET_ACTIVITY",
                "args": { "pid": std::process::id() },
                "nonce": "mochy-clear",
            });
            if Self::send_packet(stream, OP_FRAME, &frame).await.is_err() {
                *guard = None;
            }
        }
    }

    pub async fn status(&self, enabled: bool, app_id: &str) -> String {
        if !enabled {
            return "Disabled".into();
        }
        if app_id.trim().is_empty() {
            return "Missing Discord Application ID".into();
        }
        match self.ensure_connected(app_id.trim()).await {
            Ok(()) => "Connected to Discord IPC".into(),
            Err(_) => "Waiting for Discord / Vesktop desktop client".into(),
        }
    }
}

fn truncate(s: &str, max_chars: usize) -> String {
    let trimmed = s.trim();
    if trimmed.chars().count() <= max_chars {
        trimmed.to_string()
    } else {
        let mut out: String = trimmed.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}
