use crate::player::PlayerEngine;
use std::collections::HashMap;
use std::sync::Arc;
use zbus::{
    connection, interface,
    zvariant::{OwnedValue, Value},
};

struct MprisRoot;

#[interface(name = "org.mpris.MediaPlayer2")]
impl MprisRoot {
    fn raise(&self) {}
    fn quit(&self) {}

    #[zbus(property)]
    fn can_quit(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_raise(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn has_track_list(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn identity(&self) -> &'static str {
        "Mochy Linux"
    }

    #[zbus(property)]
    fn desktop_entry(&self) -> &'static str {
        "mochy-linux"
    }

    #[zbus(property)]
    fn supported_uri_schemes(&self) -> Vec<String> {
        vec!["https".into(), "http".into(), "file".into()]
    }

    #[zbus(property)]
    fn supported_mime_types(&self) -> Vec<String> {
        vec![
            "audio/mpeg".into(),
            "audio/flac".into(),
            "audio/mp4".into(),
            "audio/webm".into(),
            "audio/ogg".into(),
        ]
    }
}

struct MprisPlayer {
    engine: Arc<PlayerEngine>,
}

#[interface(name = "org.mpris.MediaPlayer2.Player")]
impl MprisPlayer {
    async fn next(&self) {
        let _ = self.engine.next_track().await;
    }

    async fn previous(&self) {
        let _ = self.engine.prev_track().await;
    }

    async fn pause(&self) {
        let _ = self.engine.set_playing(false).await;
    }

    async fn play_pause(&self) {
        let _ = self.engine.toggle_play_pause().await;
    }

    async fn stop(&self) {
        let _ = self.engine.set_playing(false).await;
    }

    async fn play(&self) {
        let _ = self.engine.set_playing(true).await;
    }

    async fn seek(&self, offset_us: i64) {
        let st = self.engine.get_state().await;
        let next_pos = (st.position_secs + (offset_us as f64 / 1_000_000.0)).max(0.0);
        let _ = self.engine.seek(next_pos).await;
    }

    #[zbus(property)]
    async fn playback_status(&self) -> String {
        let st = self.engine.get_state().await;
        if st.current_track.is_none() {
            "Stopped".into()
        } else if st.is_playing {
            "Playing".into()
        } else {
            "Paused".into()
        }
    }

    #[zbus(property)]
    async fn volume(&self) -> f64 {
        self.engine.get_state().await.volume / 100.0
    }

    #[zbus(property)]
    async fn set_volume(&self, value: f64) {
        let _ = self.engine.set_volume(value * 100.0).await;
    }

    #[zbus(property)]
    async fn position(&self) -> i64 {
        (self.engine.get_state().await.position_secs * 1_000_000.0) as i64
    }

    #[zbus(property)]
    async fn metadata(&self) -> HashMap<String, OwnedValue> {
        let mut map: HashMap<String, OwnedValue> = HashMap::new();
        let st = self.engine.get_state().await;
        if let Some(track) = st.current_track {
            if let Ok(v) = OwnedValue::try_from(Value::from(format!("/com/mochyy/track/{}", track.id.replace(':', "_")))) {
                map.insert("mpris:trackid".into(), v);
            }
            if let Ok(v) = OwnedValue::try_from(Value::from(track.title)) {
                map.insert("xesam:title".into(), v);
            }
            if let Ok(v) = OwnedValue::try_from(Value::from(vec![track.artist])) {
                map.insert("xesam:artist".into(), v);
            }
            if let Some(album) = track.album {
                if let Ok(v) = OwnedValue::try_from(Value::from(album)) {
                    map.insert("xesam:album".into(), v);
                }
            }
            if let Some(art) = track.thumbnail_url {
                if let Ok(v) = OwnedValue::try_from(Value::from(art)) {
                    map.insert("mpris:artUrl".into(), v);
                }
            }
            let len_us = (st.duration_secs * 1_000_000.0) as i64;
            if let Ok(v) = OwnedValue::try_from(Value::from(len_us)) {
                map.insert("mpris:length".into(), v);
            }
        }
        map
    }

    #[zbus(property)]
    fn can_go_next(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_go_previous(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_play(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_pause(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_seek(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_control(&self) -> bool {
        true
    }
}

/// Spawn the MPRIS2 D-Bus service (`org.mpris.MediaPlayer2.mochy`) for Hyprland/Waybar/playerctl.
pub fn spawn_mpris(engine: Arc<PlayerEngine>) {
    tauri::async_runtime::spawn(async move {
        let res = async {
            let _conn = connection::Builder::session()?
                .name("org.mpris.MediaPlayer2.mochy")?
                .serve_at("/org/mpris/MediaPlayer2", MprisRoot)?
                .serve_at("/org/mpris/MediaPlayer2", MprisPlayer { engine })?
                .build()
                .await?;
            // Keep connection alive for the lifetime of the app
            std::future::pending::<()>().await;
            Ok::<(), zbus::Error>(())
        }
        .await;

        if let Err(err) = res {
            tracing::warn!("MPRIS2 D-Bus service unavailable: {err}");
        }
    });
}
