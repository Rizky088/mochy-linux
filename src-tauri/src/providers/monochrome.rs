use crate::models::{SourceProvider, Track};
use reqwest::Client;
use serde_json::Value;

/// Search lossless FLAC tracks via a Monochrome Music API instance (e.g. https://api.monochrome.tf).
pub async fn search_monochrome(query: &str, api_base: &str) -> Result<Vec<Track>, String> {
    let base = api_base.trim_end_matches('/');
    let url = format!("{base}/search/?s={}", urlencoding::encode(query));
    let client = Client::new();
    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Monochrome search failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Monochrome HTTP {}", resp.status()));
    }

    let body: Value = resp
        .json()
        .await
        .map_err(|e| format!("Monochrome JSON parse error: {e}"))?;

    let items = body
        .pointer("/data/items")
        .or_else(|| body.pointer("/items"))
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    let mut tracks = Vec::new();
    for item in items {
        let Some(id_val) = item.get("id") else { continue };
        let id = id_val
            .as_str()
            .map(String::from)
            .or_else(|| id_val.as_i64().map(|n| n.to_string()))
            .unwrap_or_default();
        if id.is_empty() {
            continue;
        }
        let title = item
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("Unknown")
            .to_string();
        let artist = item
            .pointer("/artist/name")
            .or_else(|| item.pointer("/artists/0/name"))
            .and_then(|v| v.as_str())
            .unwrap_or("Unknown Artist")
            .to_string();
        let album = item
            .pointer("/album/title")
            .and_then(|v| v.as_str())
            .map(String::from);
        let duration_secs = item.get("duration").and_then(|v| v.as_u64()).unwrap_or(0);
        let thumbnail_url = item
            .pointer("/album/cover")
            .and_then(|v| v.as_str())
            .map(|uuid| {
                format!(
                    "https://resources.tidal.com/images/{}/640x640.jpg",
                    uuid.replace('-', "/")
                )
            });

        tracks.push(Track {
            id: format!("mono:{id}"),
            title,
            artist,
            album,
            duration_secs,
            thumbnail_url,
            source: SourceProvider::Monochrome,
            source_url: Some(format!("{base}/track/?id={id}&quality=LOSSLESS")),
            local_path: None,
            custom_cover_1x1: None,
            custom_cover_3x4: None,
        });
    }

    Ok(tracks)
}

/// Resolve a Monochrome FLAC stream URL.
pub async fn resolve_monochrome_stream(track_id: &str, api_base: &str) -> Result<String, String> {
    let raw_id = track_id.strip_prefix("mono:").unwrap_or(track_id);
    let base = api_base.trim_end_matches('/');
    let url = format!("{base}/track/?id={raw_id}&quality=LOSSLESS");
    let client = Client::new();
    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Monochrome stream request failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Monochrome stream HTTP {}", resp.status()));
    }

    let body: Value = resp
        .json()
        .await
        .map_err(|e| format!("Monochrome stream JSON error: {e}"))?;

    // Handle direct OriginalTrackUrl or array response shapes used across Monochrome instances
    if let Some(u) = body
        .pointer("/OriginalTrackUrl")
        .or_else(|| body.pointer("/data/OriginalTrackUrl"))
        .or_else(|| body.pointer("/0/OriginalTrackUrl"))
        .or_else(|| body.pointer("/data/url"))
        .and_then(|v| v.as_str())
    {
        return Ok(u.to_string());
    }

    Err("Could not find stream URL in Monochrome response".to_string())
}
