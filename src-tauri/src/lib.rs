// Mochy Linux — Native Linux ARM64/x86_64 port inspired by Mochy Music (https://github.com/realidkroo/mochy-music) & Mochy Ext
// Licensed under GPL-3.0-or-later

mod db;
mod discord;
mod downloader;
mod gdrive;
mod lyrics;
mod models;
mod modules;
mod mpris;
mod player;
mod providers;
mod scrobble;
mod theme;

use db::Database;
use downloader::DownloadManager;
use models::{
    AppSettings, DownloadItem, LyricsData, PlayerState, Playlist, RepeatMode, SourceProvider,
    ThemePalette, Track,
};
use modules::{MochyModule, ModuleManager, StoreCatalog, StoreFeedModule};
use player::PlayerEngine;
use std::sync::Arc;
use tauri::{Manager, State};

struct AppState {
    db: Arc<Database>,
    modules: Arc<ModuleManager>,
    player: Arc<PlayerEngine>,
    downloads: Arc<DownloadManager>,
}

#[tauri::command]
async fn search_tracks(
    query: String,
    provider: SourceProvider,
    state: State<'_, AppState>,
) -> Result<Vec<Track>, String> {
    let settings = state.db.load_settings();
    let results = providers::search_tracks(&query, &provider, &settings, &state.modules).await?;
    Ok(results
        .into_iter()
        .filter(|t| !state.db.is_hidden(&t.id))
        .collect())
}

#[tauri::command]
async fn play_track(
    track: Track,
    queue: Option<Vec<Track>>,
    state: State<'_, AppState>,
) -> Result<PlayerState, String> {
    state.player.play_track(track, queue).await
}

#[tauri::command]
async fn toggle_play_pause(state: State<'_, AppState>) -> Result<PlayerState, String> {
    state.player.toggle_play_pause().await
}

#[tauri::command]
async fn next_track(state: State<'_, AppState>) -> Result<PlayerState, String> {
    state.player.next_track().await
}

#[tauri::command]
async fn prev_track(state: State<'_, AppState>) -> Result<PlayerState, String> {
    state.player.prev_track().await
}

#[tauri::command]
async fn seek_to(seconds: f64, state: State<'_, AppState>) -> Result<PlayerState, String> {
    state.player.seek(seconds).await
}

#[tauri::command]
async fn set_volume(volume: f64, state: State<'_, AppState>) -> Result<PlayerState, String> {
    state.player.set_volume(volume).await
}

#[tauri::command]
async fn set_repeat_mode(mode: RepeatMode, state: State<'_, AppState>) -> Result<PlayerState, String> {
    Ok(state.player.set_repeat_mode(mode).await)
}

#[tauri::command]
async fn toggle_shuffle(state: State<'_, AppState>) -> Result<PlayerState, String> {
    Ok(state.player.toggle_shuffle().await)
}

#[tauri::command]
async fn get_player_state(state: State<'_, AppState>) -> Result<PlayerState, String> {
    Ok(state.player.get_state().await)
}

#[tauri::command]
async fn get_lyrics(track: Track, state: State<'_, AppState>) -> Result<LyricsData, String> {
    let (offset_ms, custom_lrc) = state.db.get_lyrics_override(&track.id);
    lyrics::fetch_lyrics(&track, offset_ms, custom_lrc, &state.modules).await
}

#[tauri::command]
fn save_lyrics_override(
    track_id: String,
    offset_ms: i64,
    custom_lrc: Option<String>,
    state: State<'_, AppState>,
) -> Result<(), String> {
    state
        .db
        .save_lyrics_override(&track_id, offset_ms, custom_lrc.as_deref())
}

#[tauri::command]
fn get_recent_tracks(limit: Option<usize>, state: State<'_, AppState>) -> Result<Vec<Track>, String> {
    state.db.get_recent_tracks(limit.unwrap_or(20))
}

#[tauri::command]
fn toggle_like_track(track: Track, state: State<'_, AppState>) -> Result<bool, String> {
    state.db.toggle_like(&track)
}

#[tauri::command]
fn get_liked_tracks(state: State<'_, AppState>) -> Result<Vec<Track>, String> {
    state.db.get_liked_tracks()
}

#[tauri::command]
fn hide_track(track: Track, state: State<'_, AppState>) -> Result<(), String> {
    state.db.hide_track(&track)
}

#[tauri::command]
fn unhide_track(track_id: String, state: State<'_, AppState>) -> Result<(), String> {
    state.db.unhide_track(&track_id)
}

#[tauri::command]
fn get_hidden_tracks(state: State<'_, AppState>) -> Result<Vec<Track>, String> {
    state.db.get_hidden_tracks()
}

#[tauri::command]
fn get_downloaded_tracks(state: State<'_, AppState>) -> Result<Vec<Track>, String> {
    state.db.get_downloaded_tracks()
}

#[tauri::command]
fn set_custom_cover(
    track: Track,
    aspect: String,
    path: Option<String>,
    state: State<'_, AppState>,
) -> Result<(), String> {
    state.db.upsert_track(&track)?;
    state.db.set_custom_cover(&track.id, &aspect, path.as_deref())
}

#[tauri::command]
fn create_playlist(name: String, state: State<'_, AppState>) -> Result<Playlist, String> {
    state.db.create_playlist(&name)
}

#[tauri::command]
fn get_playlists(state: State<'_, AppState>) -> Result<Vec<Playlist>, String> {
    state.db.get_playlists()
}

#[tauri::command]
fn add_to_playlist(
    playlist_id: i64,
    track: Track,
    state: State<'_, AppState>,
) -> Result<(), String> {
    state.db.add_to_playlist(playlist_id, &track)
}

#[tauri::command]
fn get_playlist_tracks(playlist_id: i64, state: State<'_, AppState>) -> Result<Vec<Track>, String> {
    state.db.get_playlist_tracks(playlist_id)
}

#[tauri::command]
fn enqueue_download(
    track: Track,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<DownloadItem>, String> {
    let settings = state.db.load_settings();
    state.downloads.enqueue(
        track,
        settings,
        Arc::clone(&state.db),
        Arc::clone(&state.modules),
        app,
    );
    Ok(state.downloads.list())
}

#[tauri::command]
fn get_downloads(state: State<'_, AppState>) -> Result<Vec<DownloadItem>, String> {
    Ok(state.downloads.list())
}

#[tauri::command]
fn cancel_active_downloads(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<DownloadItem>, String> {
    state.downloads.cancel_active(&app);
    Ok(state.downloads.list())
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    Ok(state.db.load_settings())
}

#[tauri::command]
fn save_settings(settings: AppSettings, state: State<'_, AppState>) -> Result<(), String> {
    state.db.save_settings(&settings)
}

#[tauri::command]
fn extract_wallpaper_palette(path: String) -> Result<ThemePalette, String> {
    theme::extract_palette_from_file(&path)
}

#[tauri::command]
fn list_modules(state: State<'_, AppState>) -> Result<Vec<MochyModule>, String> {
    Ok(state.modules.list())
}

#[tauri::command]
async fn install_module_from_url(
    url: String,
    state: State<'_, AppState>,
) -> Result<MochyModule, String> {
    state.modules.install_from_url(&url).await
}

#[tauri::command]
fn install_module_from_file(
    path: String,
    state: State<'_, AppState>,
) -> Result<MochyModule, String> {
    state.modules.install_from_file(&path)
}

#[tauri::command]
fn toggle_module(
    id: String,
    enabled: bool,
    state: State<'_, AppState>,
) -> Result<Vec<MochyModule>, String> {
    state.modules.toggle(&id, enabled)
}

#[tauri::command]
fn remove_module(id: String, state: State<'_, AppState>) -> Result<Vec<MochyModule>, String> {
    state.modules.remove(&id)
}

#[tauri::command]
fn activate_theme_module(
    id: Option<String>,
    state: State<'_, AppState>,
) -> Result<Option<MochyModule>, String> {
    state.modules.activate_theme(id)
}

#[tauri::command]
fn get_active_theme_module(state: State<'_, AppState>) -> Result<Option<MochyModule>, String> {
    Ok(state.modules.get_active_theme())
}

#[tauri::command]
async fn fetch_store_catalog(
    store_url: Option<String>,
    state: State<'_, AppState>,
) -> Result<StoreCatalog, String> {
    state.modules.fetch_store_catalog(store_url.as_deref()).await
}

#[tauri::command]
async fn install_store_module(
    item: StoreFeedModule,
    store_url: Option<String>,
    state: State<'_, AppState>,
) -> Result<MochyModule, String> {
    state
        .modules
        .install_store_module(&item, store_url.as_deref())
        .await
}

#[tauri::command]
fn load_module_player_bundle(
    state: State<'_, AppState>,
    module_id: String,
) -> Result<modules::ModulePlayerBundle, String> {
    state.modules.load_player_bundle(&module_id)
}

#[tauri::command]
async fn get_discord_status(state: State<'_, AppState>) -> Result<String, String> {
    Ok(state.player.discord_status().await)
}

#[tauri::command]
async fn sync_discord_presence(state: State<'_, AppState>) -> Result<(), String> {
    state.player.sync_discord_now().await;
    Ok(())
}

#[tauri::command]
async fn sign_in_gdrive(state: State<'_, AppState>) -> Result<AppSettings, String> {
    gdrive::sign_in_gdrive(&state.db).await
}

#[tauri::command]
async fn backup_to_gdrive(state: State<'_, AppState>) -> Result<gdrive::DriveBackupItem, String> {
    gdrive::backup_to_gdrive(&state.db).await
}

#[tauri::command]
async fn list_gdrive_backups(
    state: State<'_, AppState>,
) -> Result<Vec<gdrive::DriveBackupItem>, String> {
    gdrive::list_gdrive_backups(&state.db).await
}

#[tauri::command]
async fn restore_from_gdrive(
    state: State<'_, AppState>,
    file_id: String,
) -> Result<String, String> {
    gdrive::restore_from_gdrive(&state.db, &file_id).await
}

#[tauri::command]
fn export_local_backup(target_path: String) -> Result<String, String> {
    let (path, _) = gdrive::create_local_backup_zip(Some(&target_path))?;
    Ok(format!("Exported backup to {path}"))
}

#[tauri::command]
fn restore_local_backup(source_path: String) -> Result<String, String> {
    let bytes = std::fs::read(&source_path).map_err(|e| format!("Failed to read backup: {e}"))?;
    gdrive::restore_backup_zip_bytes(&bytes)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter("mochy_linux=info")
        .init();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .setup(|app| {
            let db = Arc::new(Database::open().expect("Failed to open Mochy Linux SQLite DB"));
            let modules = Arc::new(ModuleManager::open().expect("Failed to open ModuleManager"));
            let player = PlayerEngine::new(
                Arc::clone(&db),
                Arc::clone(&modules),
                app.handle().clone(),
            );
            let downloads = Arc::new(DownloadManager::new());

            mpris::spawn_mpris(Arc::clone(&player));

            app.manage(AppState {
                db,
                modules,
                player,
                downloads,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            search_tracks,
            play_track,
            toggle_play_pause,
            next_track,
            prev_track,
            seek_to,
            set_volume,
            set_repeat_mode,
            toggle_shuffle,
            get_player_state,
            get_lyrics,
            save_lyrics_override,
            get_recent_tracks,
            toggle_like_track,
            get_liked_tracks,
            hide_track,
            unhide_track,
            get_hidden_tracks,
            get_downloaded_tracks,
            set_custom_cover,
            create_playlist,
            get_playlists,
            add_to_playlist,
            get_playlist_tracks,
            enqueue_download,
            get_downloads,
            cancel_active_downloads,
            get_settings,
            save_settings,
            extract_wallpaper_palette,
            list_modules,
            install_module_from_url,
            install_module_from_file,
            toggle_module,
            remove_module,
            activate_theme_module,
            get_active_theme_module,
            fetch_store_catalog,
            install_store_module,
            load_module_player_bundle,
            get_discord_status,
            sync_discord_presence,
            sign_in_gdrive,
            backup_to_gdrive,
            list_gdrive_backups,
            restore_from_gdrive,
            export_local_backup,
            restore_local_backup,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Mochy Linux");
}
