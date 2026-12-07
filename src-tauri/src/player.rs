use crate::db::Database;
use crate::discord::DiscordRpc;
use crate::models::{PlayerState, RepeatMode, Track};
use crate::modules::ModuleManager;
use crate::providers;
use crate::scrobble;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;
use tokio::process::{Child, Command};
use tokio::sync::Mutex;

pub struct PlayerEngine {
    state: Arc<Mutex<PlayerState>>,
    ipc_path: PathBuf,
    mpv_child: Mutex<Option<Child>>,
    db: Arc<Database>,
    modules: Arc<ModuleManager>,
    discord: Arc<DiscordRpc>,
    app: AppHandle,
    scrobbled_track_id: Mutex<Option<String>>,
    last_discord_key: Mutex<String>,
}

impl PlayerEngine {
    pub fn new(db: Arc<Database>, modules: Arc<ModuleManager>, app: AppHandle) -> Arc<Self> {
        let runtime_dir = std::env::var("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| std::env::temp_dir());
        let ipc_path = runtime_dir.join(format!("mochy-linux-mpv-{}.sock", std::process::id()));

        let engine = Arc::new(Self {
            state: Arc::new(Mutex::new(PlayerState::default())),
            ipc_path,
            mpv_child: Mutex::new(None),
            db,
            modules,
            discord: Arc::new(DiscordRpc::new()),
            app,
            scrobbled_track_id: Mutex::new(None),
            last_discord_key: Mutex::new(String::new()),
        });

        let poller = Arc::clone(&engine);
        tauri::async_runtime::spawn(async move {
            poller.poll_loop().await;
        });

        engine
    }

    pub async fn discord_status(&self) -> String {
        let settings = self.db.load_settings();
        self.discord
            .status(settings.discord_rpc_enabled, &settings.discord_app_id)
            .await
    }

    pub async fn sync_discord_now(&self) {
        let settings = self.db.load_settings();
        let st = self.state.lock().await.clone();
        self.discord
            .update_presence(
                settings.discord_rpc_enabled,
                &settings.discord_app_id,
                st.current_track.as_ref(),
                st.is_playing,
                st.position_secs,
                st.duration_secs,
            )
            .await;
    }

    pub async fn get_state(&self) -> PlayerState {
        self.state.lock().await.clone()
    }

    async fn ensure_mpv(&self) -> Result<(), String> {
        let mut child_guard = self.mpv_child.lock().await;
        if let Some(ref mut child) = *child_guard {
            if child.try_wait().ok().flatten().is_none() {
                return Ok(());
            }
        }

        let _ = std::fs::remove_file(&self.ipc_path);
        let child = Command::new("mpv")
            .args([
                "--no-video",
                "--idle=yes",
                "--force-window=no",
                "--audio-client-name=Mochy Linux",
                "--cache=yes",
                "--demuxer-max-bytes=64MiB",
                &format!("--input-ipc-server={}", self.ipc_path.display()),
            ])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|e| format!("Failed to start mpv (is mpv installed?): {e}"))?;

        *child_guard = Some(child);
        drop(child_guard);

        for _ in 0..30 {
            if self.ipc_path.exists() {
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        Err("Timed out waiting for mpv IPC socket".into())
    }

    async fn send_ipc(&self, cmd: Value) -> Result<Value, String> {
        self.ensure_mpv().await?;
        let mut stream = UnixStream::connect(&self.ipc_path)
            .await
            .map_err(|e| format!("mpv IPC connect failed: {e}"))?;

        let mut payload = cmd.to_string();
        payload.push('\n');
        stream
            .write_all(payload.as_bytes())
            .await
            .map_err(|e| e.to_string())?;

        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        reader.read_line(&mut line).await.map_err(|e| e.to_string())?;
        serde_json::from_str(&line).map_err(|e| e.to_string())
    }

    async fn get_property(&self, prop: &str) -> Option<Value> {
        let resp = self
            .send_ipc(json!({ "command": ["get_property", prop] }))
            .await
            .ok()?;
        if resp.get("error").and_then(|v| v.as_str()) == Some("success") {
            resp.get("data").cloned()
        } else {
            None
        }
    }

    async fn emit_state(&self) {
        let snapshot = self.state.lock().await.clone();
        let _ = self.app.emit("player-state", snapshot);
    }

    pub async fn play_track(self: &Arc<Self>, track: Track, queue: Option<Vec<Track>>) -> Result<PlayerState, String> {
        {
            let mut st = self.state.lock().await;
            if let Some(q) = queue {
                let idx = q.iter().position(|t| t.id == track.id).unwrap_or(0);
                st.queue = q;
                st.queue_index = idx;
            } else if !st.queue.iter().any(|t| t.id == track.id) {
                st.queue.push(track.clone());
                st.queue_index = st.queue.len().saturating_sub(1);
            } else if let Some(idx) = st.queue.iter().position(|t| t.id == track.id) {
                st.queue_index = idx;
            }
            st.current_track = Some(track.clone());
            st.loading = true;
            st.error = None;
            st.position_secs = 0.0;
            st.duration_secs = track.duration_secs as f64;
        }
        self.emit_state().await;

        let settings = self.db.load_settings();
        let stream_url = match providers::resolve_stream_url(&track, &settings, &self.modules).await {
            Ok(u) => u,
            Err(err) => {
                let mut st = self.state.lock().await;
                st.loading = false;
                st.is_playing = false;
                st.error = Some(err.clone());
                drop(st);
                self.emit_state().await;
                return Err(err);
            }
        };

        let volume = self.state.lock().await.volume;
        self.send_ipc(json!({ "command": ["loadfile", stream_url, "replace"] }))
            .await?;
        let _ = self
            .send_ipc(json!({ "command": ["set_property", "pause", false] }))
            .await;
        let _ = self
            .send_ipc(json!({ "command": ["set_property", "volume", volume] }))
            .await;

        let _ = self.db.record_play(&track);
        *self.scrobbled_track_id.lock().await = None;

        {
            let mut st = self.state.lock().await;
            st.loading = false;
            st.is_playing = true;
        }
        self.emit_state().await;

        let track_clone = track.clone();
        tokio::spawn(async move {
            scrobble::update_now_playing(&track_clone, &settings).await;
        });

        Ok(self.get_state().await)
    }

    pub async fn toggle_play_pause(&self) -> Result<PlayerState, String> {
        let currently_playing = self.state.lock().await.is_playing;
        let next_pause = currently_playing;
        self.send_ipc(json!({ "command": ["set_property", "pause", next_pause] }))
            .await?;
        {
            let mut st = self.state.lock().await;
            st.is_playing = !next_pause;
        }
        self.emit_state().await;
        Ok(self.get_state().await)
    }

    pub async fn set_playing(&self, play: bool) -> Result<(), String> {
        self.send_ipc(json!({ "command": ["set_property", "pause", !play] }))
            .await?;
        self.state.lock().await.is_playing = play;
        self.emit_state().await;
        Ok(())
    }

    pub async fn seek(&self, seconds: f64) -> Result<PlayerState, String> {
        let clamped = seconds.max(0.0);
        self.send_ipc(json!({ "command": ["seek", clamped, "absolute"] }))
            .await?;
        self.state.lock().await.position_secs = clamped;
        self.emit_state().await;
        Ok(self.get_state().await)
    }

    pub async fn set_volume(&self, volume: f64) -> Result<PlayerState, String> {
        let clamped = volume.clamp(0.0, 100.0);
        let _ = self
            .send_ipc(json!({ "command": ["set_property", "volume", clamped] }))
            .await;
        self.state.lock().await.volume = clamped;
        self.emit_state().await;
        Ok(self.get_state().await)
    }

    pub async fn set_repeat_mode(&self, mode: RepeatMode) -> PlayerState {
        self.state.lock().await.repeat_mode = mode;
        self.emit_state().await;
        self.get_state().await
    }

    pub async fn toggle_shuffle(&self) -> PlayerState {
        let mut st = self.state.lock().await;
        st.shuffle = !st.shuffle;
        drop(st);
        self.emit_state().await;
        self.get_state().await
    }

    pub async fn next_track(self: &Arc<Self>) -> Result<PlayerState, String> {
        let next = {
            let st = self.state.lock().await;
            if st.queue.is_empty() {
                return Ok(st.clone());
            }
            if st.repeat_mode == RepeatMode::One {
                st.current_track.clone()
            } else {
                let len = st.queue.len();
                let mut candidate = None;
                for offset in 1..=len {
                    let idx = if st.shuffle {
                        (st.queue_index + offset * 7 + 1) % len
                    } else {
                        st.queue_index + offset
                    };
                    if idx >= len {
                        if st.repeat_mode == RepeatMode::All {
                            let wrapped = idx % len;
                            let t = &st.queue[wrapped];
                            if !self.db.is_hidden(&t.id) {
                                candidate = Some(t.clone());
                                break;
                            }
                        }
                        break;
                    }
                    let t = &st.queue[idx];
                    if !self.db.is_hidden(&t.id) {
                        candidate = Some(t.clone());
                        break;
                    }
                }
                candidate
            }
        };

        if let Some(track) = next {
            self.play_track(track, None).await
        } else {
            self.set_playing(false).await?;
            Ok(self.get_state().await)
        }
    }

    pub async fn prev_track(self: &Arc<Self>) -> Result<PlayerState, String> {
        let (pos, prev) = {
            let st = self.state.lock().await;
            let prev = if st.queue_index > 0 {
                st.queue.get(st.queue_index - 1).cloned()
            } else if st.repeat_mode == RepeatMode::All {
                st.queue.last().cloned()
            } else {
                st.current_track.clone()
            };
            (st.position_secs, prev)
        };

        if pos > 4.0 {
            return self.seek(0.0).await;
        }
        if let Some(track) = prev {
            self.play_track(track, None).await
        } else {
            Ok(self.get_state().await)
        }
    }

    async fn poll_loop(self: Arc<Self>) {
        loop {
            tokio::time::sleep(Duration::from_millis(350)).await;
            let has_track = {
                let st = self.state.lock().await;
                st.current_track.is_some() && !st.loading
            };
            if !has_track {
                continue;
            }

            let time_pos = self.get_property("time-pos").await.and_then(|v| v.as_f64());
            let duration = self.get_property("duration").await.and_then(|v| v.as_f64());
            let paused = self.get_property("pause").await.and_then(|v| v.as_bool());
            let eof = self
                .get_property("eof-reached")
                .await
                .and_then(|v| v.as_bool())
                .unwrap_or(false);

            let mut should_scrobble: Option<Track> = None;
            let mut changed = false;

            {
                let mut st = self.state.lock().await;
                if let Some(p) = time_pos {
                    if (p - st.position_secs).abs() > 0.15 {
                        st.position_secs = p;
                        changed = true;
                    }
                }
                if let Some(d) = duration {
                    if d > 0.0 && (d - st.duration_secs).abs() > 0.5 {
                        st.duration_secs = d;
                        changed = true;
                    }
                }
                if let Some(is_paused) = paused {
                    let playing = !is_paused;
                    if playing != st.is_playing {
                        st.is_playing = playing;
                        changed = true;
                    }
                }

                // Trigger scrobble once past 50% (or 240s) of track
                if let Some(ref track) = st.current_track {
                    let threshold = (st.duration_secs * 0.5).min(240.0).max(20.0);
                    if st.duration_secs > 15.0 && st.position_secs >= threshold {
                        let mut scrobbled = self.scrobbled_track_id.lock().await;
                        if scrobbled.as_deref() != Some(track.id.as_str()) {
                            *scrobbled = Some(track.id.clone());
                            should_scrobble = Some(track.clone());
                        }
                    }
                }
            }

            if let Some(track) = should_scrobble {
                let settings = self.db.load_settings();
                tokio::spawn(async move {
                    scrobble::submit_scrobble(&track, &settings).await;
                });
            }

            if eof {
                let _ = self.next_track().await;
            } else if changed {
                self.emit_state().await;
                let discord_key = {
                    let st = self.state.lock().await;
                    format!(
                        "{}:{}",
                        st.current_track.as_ref().map(|t| t.id.as_str()).unwrap_or(""),
                        st.is_playing
                    )
                };
                let mut last_key = self.last_discord_key.lock().await;
                if *last_key != discord_key {
                    *last_key = discord_key;
                    drop(last_key);
                    self.sync_discord_now().await;
                }
            }
        }
    }
}
