import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import type {
  AppSettings,
  DownloadItem,
  LyricsData,
  MochyModule,
  PlayerState,
  Playlist,
  RepeatMode,
  SourceProvider,
  StoreCatalog,
  StoreFeedModule,
  ThemePalette,
  Track,
} from "./types";

export const api = {
  searchTracks: (query: string, provider: SourceProvider) =>
    invoke<Track[]>("search_tracks", { query, provider }),

  playTrack: (track: Track, queue?: Track[]) =>
    invoke<PlayerState>("play_track", { track, queue: queue ?? null }),

  togglePlayPause: () => invoke<PlayerState>("toggle_play_pause"),
  nextTrack: () => invoke<PlayerState>("next_track"),
  prevTrack: () => invoke<PlayerState>("prev_track"),
  seekTo: (seconds: number) => invoke<PlayerState>("seek_to", { seconds }),
  setVolume: (volume: number) => invoke<PlayerState>("set_volume", { volume }),
  setRepeatMode: (mode: RepeatMode) => invoke<PlayerState>("set_repeat_mode", { mode }),
  toggleShuffle: () => invoke<PlayerState>("toggle_shuffle"),
  getPlayerState: () => invoke<PlayerState>("get_player_state"),

  getLyrics: (track: Track) => invoke<LyricsData>("get_lyrics", { track }),
  saveLyricsOverride: (trackId: string, offsetMs: number, customLrc?: string | null) =>
    invoke<void>("save_lyrics_override", { trackId, offsetMs, customLrc: customLrc ?? null }),

  getRecentTracks: (limit = 20) => invoke<Track[]>("get_recent_tracks", { limit }),
  toggleLikeTrack: (track: Track) => invoke<boolean>("toggle_like_track", { track }),
  getLikedTracks: () => invoke<Track[]>("get_liked_tracks"),
  hideTrack: (track: Track) => invoke<void>("hide_track", { track }),
  unhideTrack: (trackId: string) => invoke<void>("unhide_track", { trackId }),
  getHiddenTracks: () => invoke<Track[]>("get_hidden_tracks"),
  getDownloadedTracks: () => invoke<Track[]>("get_downloaded_tracks"),
  setCustomCover: (track: Track, aspect: "1x1" | "3x4", path: string | null) =>
    invoke<void>("set_custom_cover", { track, aspect, path }),

  createPlaylist: (name: string) => invoke<Playlist>("create_playlist", { name }),
  getPlaylists: () => invoke<Playlist[]>("get_playlists"),
  addToPlaylist: (playlistId: number, track: Track) =>
    invoke<void>("add_to_playlist", { playlistId, track }),
  getPlaylistTracks: (playlistId: number) =>
    invoke<Track[]>("get_playlist_tracks", { playlistId }),

  enqueueDownload: (track: Track) => invoke<DownloadItem[]>("enqueue_download", { track }),
  getDownloads: () => invoke<DownloadItem[]>("get_downloads"),
  cancelActiveDownloads: () => invoke<DownloadItem[]>("cancel_active_downloads"),

  getSettings: () => invoke<AppSettings>("get_settings"),
  saveSettings: (settings: AppSettings) => invoke<void>("save_settings", { settings }),
  extractWallpaperPalette: (path: string) =>
    invoke<ThemePalette>("extract_wallpaper_palette", { path }),

  listModules: () => invoke<MochyModule[]>("list_modules"),
  installModuleFromUrl: (url: string) => invoke<MochyModule>("install_module_from_url", { url }),
  installModuleFromFile: (path: string) =>
    invoke<MochyModule>("install_module_from_file", { path }),
  toggleModule: (id: string, enabled: boolean) =>
    invoke<MochyModule[]>("toggle_module", { id, enabled }),
  removeModule: (id: string) => invoke<MochyModule[]>("remove_module", { id }),
  activateThemeModule: (id: string | null) =>
    invoke<MochyModule | null>("activate_theme_module", { id }),
  getActiveThemeModule: () => invoke<MochyModule | null>("get_active_theme_module"),
  fetchStoreCatalog: (storeUrl?: string) =>
    invoke<StoreCatalog>("fetch_store_catalog", { storeUrl: storeUrl ?? null }),
  installStoreModule: (item: StoreFeedModule, storeUrl?: string) =>
    invoke<MochyModule>("install_store_module", { item, storeUrl: storeUrl ?? null }),
  loadModulePlayerBundle: (moduleId: string) =>
    invoke<import("./types").ModulePlayerBundle>("load_module_player_bundle", { moduleId }),

  getDiscordStatus: () => invoke<string>("get_discord_status"),
  syncDiscordPresence: () => invoke<void>("sync_discord_presence"),

  signInGdrive: () => invoke<AppSettings>("sign_in_gdrive"),
  backupToGdrive: () => invoke<import("./types").DriveBackupItem>("backup_to_gdrive"),
  listGdriveBackups: () => invoke<import("./types").DriveBackupItem[]>("list_gdrive_backups"),
  restoreFromGdrive: (fileId: string) => invoke<string>("restore_from_gdrive", { fileId }),
  exportLocalBackup: (targetPath: string) =>
    invoke<string>("export_local_backup", { targetPath }),
  restoreLocalBackup: (sourcePath: string) =>
    invoke<string>("restore_local_backup", { sourcePath }),

  pickMediaFile: async (title: string, extensions: string[]): Promise<string | null> => {
    const selected = await open({
      title,
      multiple: false,
      filters: [{ name: "Media", extensions }],
    });
    return typeof selected === "string" ? selected : null;
  },

  toAssetUrl: (path?: string | null) => (path ? convertFileSrc(path) : null),
};

export function isVideoPath(path?: string | null): boolean {
  if (!path) return false;
  return /\.(mp4|webm|mov|mkv)$/i.test(path);
}

export function formatTime(secs: number): string {
  if (!Number.isFinite(secs) || secs < 0) return "0:00";
  const m = Math.floor(secs / 60);
  const s = Math.floor(secs % 60);
  return `${m}:${s.toString().padStart(2, "0")}`;
}
