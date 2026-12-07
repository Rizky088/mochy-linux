pub mod innertube;
pub mod monochrome;
pub mod soundcloud;

use crate::models::{AppSettings, SourceProvider, Track};
use crate::modules::{self, ModuleManager};

pub async fn search_tracks(
    query: &str,
    provider: &SourceProvider,
    settings: &AppSettings,
    module_mgr: &ModuleManager,
) -> Result<Vec<Track>, String> {
    match provider {
        SourceProvider::Youtube => innertube::search_ytm(query).await,
        SourceProvider::Monochrome => {
            monochrome::search_monochrome(query, &settings.monochrome_api_url).await
        }
        SourceProvider::Soundcloud => soundcloud::search_soundcloud(query).await,
        SourceProvider::Local => Ok(Vec::new()),
        SourceProvider::Custom(module_id) => {
            let module = module_mgr
                .get(module_id)
                .ok_or_else(|| format!("Source module '{module_id}' not found"))?;
            if !module.enabled {
                return Err(format!("Source module '{}' is disabled", module.name));
            }
            modules::search_custom_source(&module, query).await
        }
    }
}

pub async fn resolve_stream_url(
    track: &Track,
    settings: &AppSettings,
    module_mgr: &ModuleManager,
) -> Result<String, String> {
    if let Some(ref local) = track.local_path {
        if std::path::Path::new(local).exists() {
            return Ok(local.clone());
        }
    }

    match &track.source {
        SourceProvider::Youtube => innertube::resolve_ytm_audio_url(&track.id).await,
        SourceProvider::Monochrome => {
            monochrome::resolve_monochrome_stream(&track.id, &settings.monochrome_api_url).await
        }
        SourceProvider::Soundcloud => {
            let url = track
                .source_url
                .as_deref()
                .ok_or_else(|| "Missing SoundCloud track URL".to_string())?;
            soundcloud::resolve_soundcloud_stream(url).await
        }
        SourceProvider::Local => track
            .local_path
            .clone()
            .ok_or_else(|| "Local track file not found".to_string()),
        SourceProvider::Custom(module_id) => {
            let module = module_mgr
                .get(module_id)
                .ok_or_else(|| format!("Source module '{module_id}' not found"))?;
            modules::resolve_custom_stream(&module, track).await
        }
    }
}
