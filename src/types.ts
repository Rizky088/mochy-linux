export type SourceProvider = "youtube" | "monochrome" | "soundcloud" | "local" | `module:${string}`;

export type ModuleKind = "theme" | "source";

export interface StoreFeedModule {
  id: string;
  name: string;
  moduleId?: string | null;
  version?: string | null;
  author?: string | null;
  description: string;
  kind: string;
  tags: string[];
  paid: boolean;
  locked: boolean;
  icon?: string | null;
  banner?: string | null;
  previews: string[];
  install: string;
  zipUrl?: string | null;
  link?: string | null;
  size?: number | null;
  updated?: number | null;
  downloads: number;
}

export interface StoreCatalog {
  categories: string[];
  chart: string[];
  modules: StoreFeedModule[];
}

export interface ThemeModuleSpec {
  palette?: ThemePalette | null;
  fontFamily?: string | null;
  fontFile?: string | null;
  customCss?: string | null;
  wallpaperUrl?: string | null;
  wallpaperFile?: string | null;
  cornerRadiusPx?: number | null;
  blurStrengthPx?: number | null;
  hasPlayer?: boolean;
  moduleDir?: string | null;
}

export interface ModulePlayerBundle {
  moduleDir: string;
  player: Record<string, unknown>;
  settings: unknown[];
  shaders: Record<string, string>;
}

export interface SourceFieldMap {
  id: string;
  title: string;
  artist: string;
  album?: string | null;
  durationSecs?: string | null;
  thumbnailUrl?: string | null;
  streamUrl?: string | null;
  pageUrl?: string | null;
}

export interface SourceModuleSpec {
  badge?: string | null;
  mochyWebProtocol?: boolean;
  baseUrl?: string | null;
  hasLyrics?: boolean;
  searchUrlTemplate: string;
  itemsPath?: string | null;
  fields: SourceFieldMap;
  streamUrlTemplate?: string | null;
  streamJsonPath?: string | null;
  headers?: Record<string, string> | null;
  useYtDlp?: boolean | null;
}

export interface MochyModule {
  id: string;
  name: string;
  author: string;
  version: string;
  description?: string | null;
  icon?: string | null;
  banner?: string | null;
  kind: ModuleKind;
  sourceLink?: string | null;
  enabled: boolean;
  androidOnlyCode?: boolean;
  theme?: ThemeModuleSpec | null;
  source?: SourceModuleSpec | null;
}

export interface Track {
  id: string;
  title: string;
  artist: string;
  album?: string | null;
  durationSecs: number;
  thumbnailUrl?: string | null;
  source: SourceProvider;
  sourceUrl?: string | null;
  localPath?: string | null;
  customCover1x1?: string | null;
  customCover3x4?: string | null;
}

export interface Playlist {
  id: number;
  name: string;
  createdAt: number;
  trackCount: number;
}

export interface LyricLine {
  timeMs: number;
  text: string;
}

export interface LyricsData {
  trackId: string;
  provider: string;
  synced: boolean;
  lines: LyricLine[];
  plain?: string | null;
  offsetMs: number;
}

export type RepeatMode = "off" | "all" | "one";

export interface PlayerState {
  currentTrack: Track | null;
  queue: Track[];
  queueIndex: number;
  isPlaying: boolean;
  positionSecs: number;
  durationSecs: number;
  volume: number;
  repeatMode: RepeatMode;
  shuffle: boolean;
  loading: boolean;
  error?: string | null;
}

export interface ThemePalette {
  bgPrimary: string;
  surface: string;
  surfaceAlt: string;
  accent: string;
  accentSoft: string;
  border: string;
  textPrimary: string;
  textSecondary: string;
}

export interface AppSettings {
  wallpaperPath?: string | null;
  wallpaperIsVideo: boolean;
  matchWallpaperPalette: boolean;
  hideTopGlow: boolean;
  hideBottomFade: boolean;
  animatedCover3x4: boolean;
  customFontFamily: string;
  monochromeApiUrl: string;
  lastfmApiKey: string;
  lastfmApiSecret: string;
  lastfmSessionKey: string;
  listenbrainzToken: string;
  scrobbleEnabled: boolean;
  discordRpcEnabled: boolean;
  discordAppId: string;
  gdriveClientId: string;
  gdriveClientSecret: string;
  gdriveAccessToken: string;
  gdriveRefreshToken: string;
  gdriveExpiresAt: number;
  gdriveEmail: string;
}

export interface DriveBackupItem {
  id: string;
  name: string;
  modifiedTime: string;
  size: number;
}

export interface DownloadItem {
  trackId: string;
  title: string;
  artist: string;
  status: "queued" | "downloading" | "completed" | "failed" | "cancelled";
  progress: number;
  filePath?: string | null;
}
