use crate::db::Database;
use crate::models::{AppSettings, DownloadItem, SourceProvider, Track};
use crate::providers;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter};
use tokio::process::Command;
use tokio::sync::Notify;

pub struct DownloadManager {
    items: Mutex<HashMap<String, DownloadItem>>,
    cancel_signals: Mutex<HashMap<String, Arc<Notify>>>,
}

impl DownloadManager {
    pub fn new() -> Self {
        Self {
            items: Mutex::new(HashMap::new()),
            cancel_signals: Mutex::new(HashMap::new()),
        }
    }

    pub fn list(&self) -> Vec<DownloadItem> {
        self.items
            .lock()
            .map(|m| m.values().cloned().collect())
            .unwrap_or_default()
    }

    /// Safe Cancel All: cancels only active/queued downloads and preserves completed songs.
    pub fn cancel_active(&self, app: &AppHandle) {
        if let Ok(mut signals) = self.cancel_signals.lock() {
            for (_, notify) in signals.drain() {
                notify.notify_waiters();
            }
        }
        if let Ok(mut items) = self.items.lock() {
            for item in items.values_mut() {
                if item.status == "queued" || item.status == "downloading" {
                    item.status = "cancelled".into();
                }
            }
        }
        let _ = app.emit("downloads-updated", self.list());
    }

    pub fn enqueue(
        self: &Arc<Self>,
        track: Track,
        settings: AppSettings,
        db: Arc<Database>,
        modules: Arc<crate::modules::ModuleManager>,
        app: AppHandle,
    ) {
        let cancel = Arc::new(Notify::new());
        {
            if let Ok(mut items) = self.items.lock() {
                items.insert(
                    track.id.clone(),
                    DownloadItem {
                        track_id: track.id.clone(),
                        title: track.title.clone(),
                        artist: track.artist.clone(),
                        status: "downloading".into(),
                        progress: 0.1,
                        file_path: None,
                    },
                );
            }
            if let Ok(mut sigs) = self.cancel_signals.lock() {
                sigs.insert(track.id.clone(), cancel.clone());
            }
        }
        let _ = app.emit("downloads-updated", self.list());

        let mgr = Arc::clone(self);
        tauri::async_runtime::spawn(async move {
            let dl_dir = dirs::data_local_dir()
                .unwrap_or_else(|| PathBuf::from("."))
                .join("mochy-linux")
                .join("downloads");
            let _ = std::fs::create_dir_all(&dl_dir);

            let safe_id: String = track
                .id
                .chars()
                .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
                .collect();

            let result: Result<String, String> = tokio::select! {
                _ = cancel.notified() => Err("cancelled".into()),
                res = download_track_file(&track, &settings, &modules, &dl_dir, &safe_id) => res,
            };

            if let Ok(mut sigs) = mgr.cancel_signals.lock() {
                sigs.remove(&track.id);
            }

            if let Ok(mut items) = mgr.items.lock() {
                if let Some(entry) = items.get_mut(&track.id) {
                    match result {
                        Ok(path) => {
                            let _ = db.upsert_track(&track);
                            let _ = db.set_local_path(&track.id, &path);
                            entry.status = "completed".into();
                            entry.progress = 1.0;
                            entry.file_path = Some(path);
                        }
                        Err(err) if err == "cancelled" => {
                            entry.status = "cancelled".into();
                        }
                        Err(_) => {
                            entry.status = "failed".into();
                        }
                    }
                }
            }
            let _ = app.emit("downloads-updated", mgr.list());
        });
    }
}

async fn download_track_file(
    track: &Track,
    settings: &AppSettings,
    modules: &crate::modules::ModuleManager,
    dl_dir: &PathBuf,
    safe_id: &str,
) -> Result<String, String> {
    match &track.source {
        SourceProvider::Monochrome | SourceProvider::Custom(_) => {
            let stream_url = providers::resolve_stream_url(track, settings, modules).await?;
            let ext = if matches!(track.source, SourceProvider::Monochrome) { "flac" } else { "audio" };
            let out_path = dl_dir.join(format!("{safe_id}.{ext}"));
            let bytes = reqwest::get(&stream_url)
                .await
                .map_err(|e| e.to_string())?
                .bytes()
                .await
                .map_err(|e| e.to_string())?;
            tokio::fs::write(&out_path, &bytes)
                .await
                .map_err(|e| e.to_string())?;
            Ok(out_path.to_string_lossy().to_string())
        }
        SourceProvider::Youtube | SourceProvider::Soundcloud => {
            let url = track
                .source_url
                .clone()
                .unwrap_or_else(|| format!("https://music.youtube.com/watch?v={}", track.id));
            let out_path = dl_dir.join(format!("{safe_id}.m4a"));
            let status = Command::new("yt-dlp")
                .args([
                    "-f",
                    "bestaudio[ext=m4a]/bestaudio",
                    "-o",
                    &out_path.to_string_lossy(),
                    "--no-warnings",
                    "--no-playlist",
                    &url,
                ])
                .status()
                .await
                .map_err(|e| e.to_string())?;
            if status.success() && out_path.exists() {
                Ok(out_path.to_string_lossy().to_string())
            } else {
                Err("yt-dlp download failed".into())
            }
        }
        SourceProvider::Local => track
            .local_path
            .clone()
            .ok_or_else(|| "Already local".into()),
    }
}
