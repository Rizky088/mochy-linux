use crate::models::{SourceProvider, Track};
use reqwest::Client;
use serde_json::{json, Value};
use tokio::process::Command;

const YTM_SEARCH_URL: &str = "https://music.youtube.com/youtubei/v1/search?prettyPrint=false";

/// Search YouTube Music directly via the InnerTube WEB_REMIX API (songs filter).
pub async fn search_ytm(query: &str) -> Result<Vec<Track>, String> {
    let client = Client::builder()
        .user_agent("Mozilla/5.0 (X11; Linux aarch64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
        .build()
        .map_err(|e| e.to_string())?;

    let payload = json!({
        "context": {
            "client": {
                "clientName": "WEB_REMIX",
                "clientVersion": "1.20260101.01.00",
                "hl": "en",
                "gl": "US"
            }
        },
        "query": query,
        "params": "EgWKAQIIAWoMEAMQBBAJEAoQBRAV"
    });

    let resp = client
        .post(YTM_SEARCH_URL)
        .header("Origin", "https://music.youtube.com")
        .header("Referer", "https://music.youtube.com/")
        .json(&payload)
        .send()
        .await
        .map_err(|e| format!("InnerTube request failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("InnerTube HTTP {}", resp.status()));
    }

    let body: Value = resp
        .json()
        .await
        .map_err(|e| format!("InnerTube JSON parse error: {e}"))?;

    let mut tracks = Vec::new();
    collect_music_items(&body, &mut tracks);

    // Fallback to yt-dlp ytsearch if InnerTube returns empty (e.g. regional/layout shift)
    if tracks.is_empty() {
        return search_yt_dlp_fallback(query).await;
    }

    Ok(tracks)
}

fn collect_music_items(value: &Value, out: &mut Vec<Track>) {
    match value {
        Value::Object(map) => {
            if let Some(renderer) = map.get("musicResponsiveListItemRenderer") {
                if let Some(track) = parse_responsive_item(renderer) {
                    if !out.iter().any(|t| t.id == track.id) {
                        out.push(track);
                    }
                }
            }
            for v in map.values() {
                collect_music_items(v, out);
            }
        }
        Value::Array(arr) => {
            for v in arr {
                collect_music_items(v, out);
            }
        }
        _ => {}
    }
}

fn parse_responsive_item(item: &Value) -> Option<Track> {
    let video_id = item
        .pointer("/playlistItemData/videoId")
        .or_else(|| item.pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/videoId"))
        .and_then(|v| v.as_str())?
        .to_string();

    let flex_cols = item.pointer("/flexColumns")?.as_array()?;
    let title = flex_cols
        .first()
        .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text/runs/0/text"))
        .and_then(|v| v.as_str())
        .unwrap_or("Unknown Title")
        .to_string();

    let mut artist = String::from("Unknown Artist");
    let mut album: Option<String> = None;
    let mut duration_secs: u64 = 0;

    if let Some(runs) = flex_cols
        .get(1)
        .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text/runs"))
        .and_then(|v| v.as_array())
    {
        let parts: Vec<&str> = runs
            .iter()
            .filter_map(|r| r.get("text").and_then(|t| t.as_str()))
            .map(str::trim)
            .filter(|s| !s.is_empty() && *s != "•" && *s != "·" && *s != "Song" && *s != "Video")
            .collect();

        if let Some(first) = parts.first() {
            artist = (*first).to_string();
        }
        if let Some(last) = parts.last() {
            if let Some(secs) = parse_duration_str(last) {
                duration_secs = secs;
                if parts.len() >= 3 {
                    album = Some(parts[1].to_string());
                }
            } else if parts.len() >= 2 {
                album = Some(parts[1].to_string());
            }
        }
    }

    let thumbnail_url = item
        .pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.last())
        .and_then(|t| t.get("url"))
        .and_then(|u| u.as_str())
        .map(|u| u.replace("w120-h120", "w544-h544"));

    Some(Track {
        id: video_id.clone(),
        title,
        artist,
        album,
        duration_secs,
        thumbnail_url,
        source: SourceProvider::Youtube,
        source_url: Some(format!("https://music.youtube.com/watch?v={video_id}")),
        local_path: None,
        custom_cover_1x1: None,
        custom_cover_3x4: None,
    })
}

fn parse_duration_str(s: &str) -> Option<u64> {
    let parts: Vec<u64> = s.split(':').map(|p| p.parse::<u64>().ok()).collect::<Option<_>>()?;
    match parts.as_slice() {
        [m, s] => Some(m * 60 + s),
        [h, m, s] => Some(h * 3600 + m * 60 + s),
        _ => None,
    }
}

async fn search_yt_dlp_fallback(query: &str) -> Result<Vec<Track>, String> {
    let output = Command::new("yt-dlp")
        .args([
            "--flat-playlist",
            "--dump-json",
            "--no-warnings",
            &format!("ytsearch12:{query}"),
        ])
        .output()
        .await
        .map_err(|e| format!("yt-dlp not available: {e}"))?;

    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).to_string());
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut tracks = Vec::new();
    for line in stdout.lines() {
        if let Ok(v) = serde_json::from_str::<Value>(line) {
            let Some(id) = v.get("id").and_then(|x| x.as_str()) else { continue };
            let title = v.get("title").and_then(|x| x.as_str()).unwrap_or("Unknown").to_string();
            let artist = v
                .get("channel")
                .or_else(|| v.get("uploader"))
                .and_then(|x| x.as_str())
                .unwrap_or("Unknown Artist")
                .to_string();
            let duration_secs = v.get("duration").and_then(|x| x.as_f64()).unwrap_or(0.0) as u64;
            let thumb = v
                .get("thumbnails")
                .and_then(|t| t.as_array())
                .and_then(|arr| arr.last())
                .and_then(|t| t.get("url"))
                .and_then(|u| u.as_str())
                .map(String::from)
                .or_else(|| Some(format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg")));

            tracks.push(Track {
                id: id.to_string(),
                title,
                artist,
                album: None,
                duration_secs,
                thumbnail_url: thumb,
                source: SourceProvider::Youtube,
                source_url: Some(format!("https://music.youtube.com/watch?v={id}")),
                local_path: None,
                custom_cover_1x1: None,
                custom_cover_3x4: None,
            });
        }
    }
    Ok(tracks)
}

/// Resolve direct best-audio stream URL via yt-dlp (resilient to YouTube cipher/PO-token updates).
pub async fn resolve_ytm_audio_url(video_id: &str) -> Result<String, String> {
    let url = format!("https://music.youtube.com/watch?v={video_id}");
    let output = Command::new("yt-dlp")
        .args([
            "-f",
            "bestaudio[ext=webm]/bestaudio[ext=m4a]/bestaudio",
            "-g",
            "--no-warnings",
            "--no-playlist",
            &url,
        ])
        .output()
        .await
        .map_err(|e| format!("Failed to run yt-dlp: {e}"))?;

    if !output.status.success() {
        return Err(format!(
            "yt-dlp failed: {}",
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
        return Err("yt-dlp returned empty audio URL".to_string());
    }
    Ok(stream)
}
