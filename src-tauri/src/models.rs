use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceProvider {
    Youtube,
    Monochrome,
    Soundcloud,
    Local,
    Custom(String),
}

impl SourceProvider {
    pub fn as_str(&self) -> String {
        match self {
            Self::Youtube => "youtube".into(),
            Self::Monochrome => "monochrome".into(),
            Self::Soundcloud => "soundcloud".into(),
            Self::Local => "local".into(),
            Self::Custom(id) => format!("module:{id}"),
        }
    }

    pub fn from_str(s: &str) -> Self {
        if let Some(id) = s.strip_prefix("module:") {
            return Self::Custom(id.to_string());
        }
        match s.to_lowercase().as_str() {
            "monochrome" => Self::Monochrome,
            "soundcloud" => Self::Soundcloud,
            "local" => Self::Local,
            _ => Self::Youtube,
        }
    }
}

impl Serialize for SourceProvider {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.as_str())
    }
}

impl<'de> Deserialize<'de> for SourceProvider {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        Ok(Self::from_str(&s))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_secs: u64,
    pub thumbnail_url: Option<String>,
    pub source: SourceProvider,
    pub source_url: Option<String>,
    pub local_path: Option<String>,
    pub custom_cover_1x1: Option<String>,
    pub custom_cover_3x4: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Playlist {
    pub id: i64,
    pub name: String,
    pub created_at: i64,
    pub track_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricLine {
    pub time_ms: i64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsData {
    pub track_id: String,
    pub provider: String,
    pub synced: bool,
    pub lines: Vec<LyricLine>,
    pub plain: Option<String>,
    pub offset_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum RepeatMode {
    Off,
    All,
    One,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerState {
    pub current_track: Option<Track>,
    pub queue: Vec<Track>,
    pub queue_index: usize,
    pub is_playing: bool,
    pub position_secs: f64,
    pub duration_secs: f64,
    pub volume: f64,
    pub repeat_mode: RepeatMode,
    pub shuffle: bool,
    pub loading: bool,
    pub error: Option<String>,
}

impl Default for PlayerState {
    fn default() -> Self {
        Self {
            current_track: None,
            queue: Vec::new(),
            queue_index: 0,
            is_playing: false,
            position_secs: 0.0,
            duration_secs: 0.0,
            volume: 85.0,
            repeat_mode: RepeatMode::Off,
            shuffle: false,
            loading: false,
            error: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemePalette {
    pub bg_primary: String,
    pub surface: String,
    pub surface_alt: String,
    pub accent: String,
    pub accent_soft: String,
    pub border: String,
    pub text_primary: String,
    pub text_secondary: String,
}

impl Default for ThemePalette {
    fn default() -> Self {
        Self {
            bg_primary: "#0f1117".into(),
            surface: "rgba(24, 27, 38, 0.72)".into(),
            surface_alt: "rgba(35, 40, 56, 0.65)".into(),
            accent: "#cba6f7".into(),
            accent_soft: "rgba(203, 166, 247, 0.22)".into(),
            border: "rgba(255, 255, 255, 0.10)".into(),
            text_primary: "#f3f4f6".into(),
            text_secondary: "#a1a8b8".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub wallpaper_path: Option<String>,
    pub wallpaper_is_video: bool,
    pub match_wallpaper_palette: bool,
    pub hide_top_glow: bool,
    pub hide_bottom_fade: bool,
    pub animated_cover_3x4: bool,
    pub custom_font_family: String,
    pub monochrome_api_url: String,
    pub lastfm_api_key: String,
    pub lastfm_api_secret: String,
    pub lastfm_session_key: String,
    pub listenbrainz_token: String,
    pub scrobble_enabled: bool,
    pub discord_rpc_enabled: bool,
    pub discord_app_id: String,
    pub gdrive_client_id: String,
    pub gdrive_client_secret: String,
    pub gdrive_access_token: String,
    pub gdrive_refresh_token: String,
    pub gdrive_expires_at: i64,
    pub gdrive_email: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            wallpaper_path: None,
            wallpaper_is_video: false,
            match_wallpaper_palette: true,
            hide_top_glow: false,
            hide_bottom_fade: false,
            animated_cover_3x4: true,
            custom_font_family: "Inter, system-ui, sans-serif".into(),
            monochrome_api_url: "https://api.monochrome.tf".into(),
            lastfm_api_key: String::new(),
            lastfm_api_secret: String::new(),
            lastfm_session_key: String::new(),
            listenbrainz_token: String::new(),
            scrobble_enabled: false,
            discord_rpc_enabled: true,
            discord_app_id: "1366742856171851836".into(),
            gdrive_client_id: String::new(),
            gdrive_client_secret: String::new(),
            gdrive_access_token: String::new(),
            gdrive_refresh_token: String::new(),
            gdrive_expires_at: 0,
            gdrive_email: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadItem {
    pub track_id: String,
    pub title: String,
    pub artist: String,
    pub status: String, // "queued" | "downloading" | "completed" | "failed" | "cancelled"
    pub progress: f32,
    pub file_path: Option<String>,
}
