use crate::models::{LyricLine, LyricsData, Track};
use crate::modules::{self, ModuleManager};
use reqwest::Client;
use serde_json::Value;

/// Fetch synced or plain lyrics from installed Mochy WebModules, LRCLIB, and Better Lyrics fallback.
pub async fn fetch_lyrics(
    track: &Track,
    offset_ms: i64,
    custom_lrc: Option<String>,
    module_mgr: &ModuleManager,
) -> Result<LyricsData, String> {
    if let Some(lrc) = custom_lrc {
        let lines = parse_lrc(&lrc);
        return Ok(LyricsData {
            track_id: track.id.clone(),
            provider: "Custom".into(),
            synced: !lines.is_empty(),
            lines,
            plain: Some(lrc),
            offset_ms,
        });
    }

    if let Some((provider_name, raw_lrc)) = modules::fetch_web_module_lyrics(module_mgr, track).await {
        let lines = parse_lrc(&raw_lrc);
        return Ok(LyricsData {
            track_id: track.id.clone(),
            provider: provider_name,
            synced: !lines.is_empty(),
            lines,
            plain: Some(raw_lrc),
            offset_ms,
        });
    }

    let client = Client::builder()
        .user_agent("MochyLinux/0.1.0 (https://github.com/Rizky088/Mochy-Music-Ext)")
        .build()
        .map_err(|e| e.to_string())?;

    // 1. Try LRCLIB exact match
    if let Ok(mut data) = fetch_lrclib(&client, track).await {
        data.offset_ms = offset_ms;
        return Ok(data);
    }

    // 2. Try Better Lyrics API fallback
    if let Ok(mut data) = fetch_better_lyrics(&client, track).await {
        data.offset_ms = offset_ms;
        return Ok(data);
    }

    Err("No lyrics found for this track".into())
}

async fn fetch_lrclib(client: &Client, track: &Track) -> Result<LyricsData, String> {
    let mut url = format!(
        "https://lrclib.net/api/get?track_name={}&artist_name={}",
        urlencoding::encode(&track.title),
        urlencoding::encode(&track.artist)
    );
    if track.duration_secs > 0 {
        url.push_str(&format!("&duration={}", track.duration_secs));
    }

    let resp = client.get(&url).send().await.map_err(|e| e.to_string())?;
    let body: Value = if resp.status().is_success() {
        resp.json().await.map_err(|e| e.to_string())?
    } else {
        // Fallback to LRCLIB search endpoint
        let search_url = format!(
            "https://lrclib.net/api/search?q={}",
            urlencoding::encode(&format!("{} {}", track.artist, track.title))
        );
        let sresp = client.get(&search_url).send().await.map_err(|e| e.to_string())?;
        let arr: Vec<Value> = sresp.json().await.map_err(|e| e.to_string())?;
        arr.into_iter().next().ok_or("Not found on LRCLIB")?
    };

    if let Some(synced) = body.get("syncedLyrics").and_then(|v| v.as_str()) {
        let lines = parse_lrc(synced);
        if !lines.is_empty() {
            return Ok(LyricsData {
                track_id: track.id.clone(),
                provider: "LRCLIB".into(),
                synced: true,
                lines,
                plain: body.get("plainLyrics").and_then(|v| v.as_str()).map(String::from),
                offset_ms: 0,
            });
        }
    }

    if let Some(plain) = body.get("plainLyrics").and_then(|v| v.as_str()) {
        return Ok(LyricsData {
            track_id: track.id.clone(),
            provider: "LRCLIB".into(),
            synced: false,
            lines: Vec::new(),
            plain: Some(plain.to_string()),
            offset_ms: 0,
        });
    }

    Err("Empty LRCLIB result".into())
}

async fn fetch_better_lyrics(client: &Client, track: &Track) -> Result<LyricsData, String> {
    let url = format!(
        "https://lyrics-api.boidu.dev/getLyrics?s={}&a={}",
        urlencoding::encode(&track.title),
        urlencoding::encode(&track.artist)
    );
    let resp = client.get(&url).send().await.map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err("Not found on Better Lyrics".into());
    }
    let body: Value = resp.json().await.map_err(|e| e.to_string())?;
    let ttml_or_lrc = body
        .get("lrc")
        .or_else(|| body.get("lyrics"))
        .and_then(|v| v.as_str())
        .ok_or("No lyrics field")?;

    let lines = parse_lrc(ttml_or_lrc);
    Ok(LyricsData {
        track_id: track.id.clone(),
        provider: "Better Lyrics".into(),
        synced: !lines.is_empty(),
        lines,
        plain: Some(ttml_or_lrc.to_string()),
        offset_ms: 0,
    })
}

/// Parse standard `[mm:ss.xx]` or `[mm:ss.xxx]` LRC text into sorted timed lines.
pub fn parse_lrc(lrc: &str) -> Vec<LyricLine> {
    let mut lines = Vec::new();
    for raw in lrc.lines() {
        let trimmed = raw.trim();
        if !trimmed.starts_with('[') {
            continue;
        }
        let Some(close_idx) = trimmed.find(']') else { continue };
        let ts = &trimmed[1..close_idx];
        let text = trimmed[close_idx + 1..].trim().to_string();
        if let Some(time_ms) = parse_lrc_timestamp(ts) {
            lines.push(LyricLine { time_ms, text });
        }
    }
    lines.sort_by_key(|l| l.time_ms);
    lines
}

fn parse_lrc_timestamp(ts: &str) -> Option<i64> {
    let (mins_str, rest) = ts.split_once(':')?;
    let mins: i64 = mins_str.parse().ok()?;
    let (secs_str, frac_str) = match rest.split_once('.') {
        Some((s, f)) => (s, f),
        None => (rest, "0"),
    };
    let secs: i64 = secs_str.parse().ok()?;
    let frac: i64 = match frac_str.len() {
        0 => 0,
        1 => frac_str.parse::<i64>().ok()? * 100,
        2 => frac_str.parse::<i64>().ok()? * 10,
        _ => frac_str[..3].parse::<i64>().ok()?,
    };
    Some((mins * 60 + secs) * 1000 + frac)
}
