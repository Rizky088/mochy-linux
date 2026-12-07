use crate::models::{AppSettings, Track};
use chrono::Utc;
use reqwest::Client;
use serde_json::json;
use std::collections::BTreeMap;

/// Send Now Playing update to Last.fm (with user-supplied API key/secret) and/or ListenBrainz.
pub async fn update_now_playing(track: &Track, settings: &AppSettings) {
    if !settings.scrobble_enabled {
        return;
    }
    let client = Client::new();

    if !settings.lastfm_api_key.is_empty()
        && !settings.lastfm_api_secret.is_empty()
        && !settings.lastfm_session_key.is_empty()
    {
        let mut params = BTreeMap::new();
        params.insert("method", "track.updateNowPlaying".to_string());
        params.insert("api_key", settings.lastfm_api_key.clone());
        params.insert("sk", settings.lastfm_session_key.clone());
        params.insert("artist", track.artist.clone());
        params.insert("track", track.title.clone());
        if let Some(ref album) = track.album {
            params.insert("album", album.clone());
        }
        let _ = send_lastfm(&client, params, &settings.lastfm_api_secret).await;
    }

    if !settings.listenbrainz_token.is_empty() {
        let payload = json!({
            "listen_type": "playing_now",
            "payload": [{
                "track_metadata": {
                    "artist_name": track.artist,
                    "track_name": track.title,
                    "release_name": track.album
                }
            }]
        });
        let _ = client
            .post("https://api.listenbrainz.org/1/submit-listens")
            .header("Authorization", format!("Token {}", settings.listenbrainz_token))
            .json(&payload)
            .send()
            .await;
    }
}

/// Submit a completed listen scrobble to Last.fm and/or ListenBrainz.
pub async fn submit_scrobble(track: &Track, settings: &AppSettings) {
    if !settings.scrobble_enabled {
        return;
    }
    let client = Client::new();
    let ts = Utc::now().timestamp();

    if !settings.lastfm_api_key.is_empty()
        && !settings.lastfm_api_secret.is_empty()
        && !settings.lastfm_session_key.is_empty()
    {
        let mut params = BTreeMap::new();
        params.insert("method", "track.scrobble".to_string());
        params.insert("api_key", settings.lastfm_api_key.clone());
        params.insert("sk", settings.lastfm_session_key.clone());
        params.insert("artist", track.artist.clone());
        params.insert("track", track.title.clone());
        params.insert("timestamp", ts.to_string());
        if let Some(ref album) = track.album {
            params.insert("album", album.clone());
        }
        let _ = send_lastfm(&client, params, &settings.lastfm_api_secret).await;
    }

    if !settings.listenbrainz_token.is_empty() {
        let payload = json!({
            "listen_type": "single",
            "payload": [{
                "listened_at": ts,
                "track_metadata": {
                    "artist_name": track.artist,
                    "track_name": track.title,
                    "release_name": track.album
                }
            }]
        });
        let _ = client
            .post("https://api.listenbrainz.org/1/submit-listens")
            .header("Authorization", format!("Token {}", settings.listenbrainz_token))
            .json(&payload)
            .send()
            .await;
    }
}

async fn send_lastfm(
    client: &Client,
    mut params: BTreeMap<&str, String>,
    secret: &str,
) -> Result<(), String> {
    let mut sig_input = String::new();
    for (k, v) in &params {
        sig_input.push_str(k);
        sig_input.push_str(v);
    }
    sig_input.push_str(secret);
    let digest = format!("{:x}", md5::compute(sig_input.as_bytes()));
    params.insert("api_sig", digest);
    params.insert("format", "json".to_string());

    client
        .post("https://ws.audioscrobbler.com/2.0/")
        .form(&params)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}
