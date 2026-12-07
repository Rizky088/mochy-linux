use crate::models::{SourceProvider, Track};
use serde_json::Value;
use tokio::process::Command;

/// Search SoundCloud tracks using yt-dlp's scsearch extractor.
pub async fn search_soundcloud(query: &str) -> Result<Vec<Track>, String> {
    let output = Command::new("yt-dlp")
        .args([
            "--flat-playlist",
            "--dump-json",
            "--no-warnings",
            &format!("scsearch12:{query}"),
        ])
        .output()
        .await
        .map_err(|e| format!("Failed to execute yt-dlp: {e}"))?;

    if !output.status.success() {
        return Err(format!(
            "SoundCloud search failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut tracks = Vec::new();

    for line in stdout.lines() {
        if let Ok(v) = serde_json::from_str::<Value>(line) {
            let Some(id) = v.get("id").and_then(|x| x.as_str()) else { continue };
            let url = v
                .get("url")
                .or_else(|| v.get("webpage_url"))
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string();
            if url.is_empty() {
                continue;
            }
            let title = v
                .get("title")
                .and_then(|x| x.as_str())
                .unwrap_or("Unknown Track")
                .to_string();
            let artist = v
                .get("uploader")
                .or_else(|| v.get("channel"))
                .and_then(|x| x.as_str())
                .unwrap_or("SoundCloud Artist")
                .to_string();
            let duration_secs = v.get("duration").and_then(|x| x.as_f64()).unwrap_or(0.0) as u64;
            let thumbnail_url = v
                .get("thumbnail")
                .and_then(|x| x.as_str())
                .map(String::from)
                .or_else(|| {
                    v.get("thumbnails")
                        .and_then(|t| t.as_array())
                        .and_then(|arr| arr.last())
                        .and_then(|t| t.get("url"))
                        .and_then(|u| u.as_str())
                        .map(String::from)
                });

            tracks.push(Track {
                id: format!("sc:{id}"),
                title,
                artist,
                album: None,
                duration_secs,
                thumbnail_url,
                source: SourceProvider::Soundcloud,
                source_url: Some(url),
                local_path: None,
                custom_cover_1x1: None,
                custom_cover_3x4: None,
            });
        }
    }

    Ok(tracks)
}

pub async fn resolve_soundcloud_stream(url: &str) -> Result<String, String> {
    let output = Command::new("yt-dlp")
        .args(["-f", "bestaudio", "-g", "--no-warnings", url])
        .output()
        .await
        .map_err(|e| format!("Failed to execute yt-dlp: {e}"))?;

    if !output.status.success() {
        return Err(format!(
            "SoundCloud stream error: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }

    let stream = String::from_utf8_lossy(&output.stdout)
        .lines()
        .next()
        .unwrap_or("")
        .trim()
        .to_string();

    if stream.is_empty() {
        return Err("Empty SoundCloud stream URL".to_string());
    }
    Ok(stream)
}
