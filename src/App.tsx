import { useEffect, useMemo, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  Blocks,
  Check,
  Download,
  EyeOff,
  FileUp,
  Heart,
  Home,
  Image as ImageIcon,
  Library,
  Link2,
  Maximize2,
  Mic2,
  Pause,
  Play,
  Plus,
  RefreshCw,
  Repeat,
  Repeat1,
  Search,
  Settings as SettingsIcon,
  Shuffle,
  SkipBack,
  SkipForward,
  Store,
  Trash2,
  Volume2,
  X,
} from "lucide-react";
import { api, formatTime, isVideoPath } from "./api";
import { ModulePlayerView } from "./ModulePlayerView";
import type {
  AppSettings,
  DownloadItem,
  LyricsData,
  MochyModule,
  ModulePlayerBundle,
  PlayerState,
  Playlist,
  SourceProvider,
  StoreCatalog,
  StoreFeedModule,
  ThemePalette,
  Track,
} from "./types";

type NavTab = "home" | "search" | "library" | "lyrics" | "modules" | "settings";
type LibrarySubTab = "liked" | "playlists" | "downloads" | "hidden";
type ModulesSubTab = "store" | "installed";
type StoreSort = "featured" | "downloads" | "updated" | "az";

const DEFAULT_PALETTE: ThemePalette = {
  bgPrimary: "#0f1117",
  surface: "rgba(24, 27, 38, 0.72)",
  surfaceAlt: "rgba(35, 40, 56, 0.65)",
  accent: "#cba6f7",
  accentSoft: "rgba(203, 166, 247, 0.22)",
  border: "rgba(255, 255, 255, 0.10)",
  textPrimary: "#f3f4f6",
  textSecondary: "#a1a8b8",
};

const DEFAULT_SETTINGS: AppSettings = {
  wallpaperPath: null,
  wallpaperIsVideo: false,
  matchWallpaperPalette: true,
  hideTopGlow: false,
  hideBottomFade: false,
  animatedCover3x4: true,
  customFontFamily: "Inter, system-ui, sans-serif",
  monochromeApiUrl: "https://api.monochrome.tf",
  lastfmApiKey: "",
  lastfmApiSecret: "",
  lastfmSessionKey: "",
  listenbrainzToken: "",
  scrobbleEnabled: false,
  discordRpcEnabled: true,
  discordAppId: "1366742856171851836",
  gdriveClientId: "",
  gdriveClientSecret: "",
  gdriveAccessToken: "",
  gdriveRefreshToken: "",
  gdriveExpiresAt: 0,
  gdriveEmail: "",
};

function applyPalette(p: ThemePalette) {
  const root = document.documentElement;
  root.style.setProperty("--bg-primary", p.bgPrimary);
  root.style.setProperty("--surface", p.surface);
  root.style.setProperty("--surface-alt", p.surfaceAlt);
  root.style.setProperty("--accent", p.accent);
  root.style.setProperty("--accent-soft", p.accentSoft);
  root.style.setProperty("--border", p.border);
  root.style.setProperty("--text-primary", p.textPrimary);
  root.style.setProperty("--text-secondary", p.textSecondary);
}

function applyThemeModuleStyle(mod: MochyModule | null, fallbackFont: string) {
  let styleEl = document.getElementById("mochy-theme-module-css") as HTMLStyleElement | null;
  if (!styleEl) {
    styleEl = document.createElement("style");
    styleEl.id = "mochy-theme-module-css";
    document.head.appendChild(styleEl);
  }
  if (!mod || !mod.theme) {
    applyPalette(DEFAULT_PALETTE);
    document.documentElement.style.setProperty("--font-family", fallbackFont);
    styleEl.textContent = "";
    return;
  }
  if (mod.theme.palette) {
    applyPalette(mod.theme.palette);
  }
  let css = "";
  let chosenFont = mod.theme.fontFamily || fallbackFont;
  if (mod.theme.fontFile) {
    const fontUrl = api.toAssetUrl(mod.theme.fontFile);
    if (fontUrl) {
      css += `@font-face { font-family: "MochyModuleFont"; src: url("${fontUrl}"); font-display: swap; }\n`;
      chosenFont = `"MochyModuleFont", ${chosenFont}`;
    }
  }
  if (mod.theme.customCss) {
    css += mod.theme.customCss;
  }
  document.documentElement.style.setProperty("--font-family", chosenFont);
  styleEl.textContent = css;
}

export default function App() {
  const [tab, setTab] = useState<NavTab>("home");
  const [libTab, setLibTab] = useState<LibrarySubTab>("liked");
  const [expanded, setExpanded] = useState(false);

  const [player, setPlayer] = useState<PlayerState>({
    currentTrack: null,
    queue: [],
    queueIndex: 0,
    isPlaying: false,
    positionSecs: 0,
    durationSecs: 0,
    volume: 85,
    repeatMode: "off",
    shuffle: false,
    loading: false,
  });

  const [query, setQuery] = useState("");
  const [source, setSource] = useState<SourceProvider>("youtube");
  const [searchResults, setSearchResults] = useState<Track[]>([]);
  const [searching, setSearching] = useState(false);
  const [searchError, setSearchError] = useState<string | null>(null);

  const [recentTracks, setRecentTracks] = useState<Track[]>([]);
  const [likedTracks, setLikedTracks] = useState<Track[]>([]);
  const [hiddenTracks, setHiddenTracks] = useState<Track[]>([]);
  const [downloadedTracks, setDownloadedTracks] = useState<Track[]>([]);
  const [downloads, setDownloads] = useState<DownloadItem[]>([]);
  const [playlists, setPlaylists] = useState<Playlist[]>([]);
  const [selectedPlaylist, setSelectedPlaylist] = useState<Playlist | null>(null);
  const [playlistTracks, setPlaylistTracks] = useState<Track[]>([]);
  const [newPlaylistName, setNewPlaylistName] = useState("");

  const [lyrics, setLyrics] = useState<LyricsData | null>(null);
  const [lyricsStatus, setLyricsStatus] = useState<string>("");

  const [modules, setModules] = useState<MochyModule[]>([]);
  const [activeThemeMod, setActiveThemeMod] = useState<MochyModule | null>(null);
  const [playerBundle, setPlayerBundle] = useState<ModulePlayerBundle | null>(null);
  const [moduleUrlInput, setModuleUrlInput] = useState("");
  const [moduleStatus, setModuleStatus] = useState<string | null>(null);
  const [installingModule, setInstallingModule] = useState(false);

  useEffect(() => {
    if (activeThemeMod?.theme?.hasPlayer) {
      api
        .loadModulePlayerBundle(activeThemeMod.id)
        .then(setPlayerBundle)
        .catch(() => setPlayerBundle(null));
    } else {
      setPlayerBundle(null);
    }
  }, [activeThemeMod?.id, activeThemeMod?.theme?.hasPlayer]);

  const [modulesSubTab, setModulesSubTab] = useState<ModulesSubTab>("store");
  const [storeCatalog, setStoreCatalog] = useState<StoreCatalog | null>(null);
  const [storeLoading, setStoreLoading] = useState(false);
  const [storeError, setStoreError] = useState<string | null>(null);
  const [storeCategory, setStoreCategory] = useState<string>("all");
  const [storeSort, setStoreSort] = useState<StoreSort>("featured");
  const [storeQuery, setStoreQuery] = useState("");
  const [installingStoreId, setInstallingStoreId] = useState<string | null>(null);

  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [discordStatus, setDiscordStatus] = useState<string>("");
  const [driveBackups, setDriveBackups] = useState<import("./types").DriveBackupItem[]>([]);
  const [driveStatus, setDriveStatus] = useState<string | null>(null);
  const [driveBusy, setDriveBusy] = useState(false);

  const likedIds = useMemo(() => new Set(likedTracks.map((t) => t.id)), [likedTracks]);
  const enabledSourceModules = useMemo(
    () => modules.filter((m) => m.kind === "source" && m.enabled),
    [modules],
  );
  const themeModules = useMemo(() => modules.filter((m) => m.kind === "theme"), [modules]);
  const installedModuleIds = useMemo(() => new Set(modules.map((m) => m.id)), [modules]);

  const loadStoreCatalog = async () => {
    setStoreLoading(true);
    setStoreError(null);
    try {
      const cat = await api.fetchStoreCatalog();
      setStoreCatalog(cat);
    } catch (err) {
      setStoreError(String(err));
    } finally {
      setStoreLoading(false);
    }
  };

  useEffect(() => {
    if (tab === "modules" && !storeCatalog && !storeLoading) {
      loadStoreCatalog();
    }
  }, [tab]);

  const filteredStoreModules = useMemo(() => {
    if (!storeCatalog) return [];
    const q = storeQuery.trim().toLowerCase();
    const chartOrder = new Map(storeCatalog.chart.map((id, i) => [id, i]));
    const list = storeCatalog.modules.filter((m) => {
      if (storeCategory !== "all") {
        const cat = storeCategory.toLowerCase();
        const matchesKind = m.kind.toLowerCase() === cat;
        const matchesTag = m.tags.some((t) => t.toLowerCase() === cat);
        if (!matchesKind && !matchesTag) return false;
      }
      if (q) {
        const hay = `${m.name} ${m.author || ""} ${m.description} ${m.kind} ${m.tags.join(" ")}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });

    return [...list].sort((a, b) => {
      if (storeSort === "downloads") return (b.downloads || 0) - (a.downloads || 0);
      if (storeSort === "updated") return (b.updated || 0) - (a.updated || 0);
      if (storeSort === "az") return a.name.localeCompare(b.name);
      const ai = chartOrder.has(a.id) ? chartOrder.get(a.id)! : 9999;
      const bi = chartOrder.has(b.id) ? chartOrder.get(b.id)! : 9999;
      if (ai !== bi) return ai - bi;
      return (b.downloads || 0) - (a.downloads || 0);
    });
  }, [storeCatalog, storeCategory, storeQuery, storeSort]);

  const refreshLibrary = async () => {
    const [recent, liked, hidden, dlTracks, dlItems, pls] = await Promise.all([
      api.getRecentTracks(24).catch(() => []),
      api.getLikedTracks().catch(() => []),
      api.getHiddenTracks().catch(() => []),
      api.getDownloadedTracks().catch(() => []),
      api.getDownloads().catch(() => []),
      api.getPlaylists().catch(() => []),
    ]);
    setRecentTracks(recent);
    setLikedTracks(liked);
    setHiddenTracks(hidden);
    setDownloadedTracks(dlTracks);
    setDownloads(dlItems);
    setPlaylists(pls);
  };

  const refreshModules = async (currentFont?: string) => {
    const [list, activeTheme] = await Promise.all([
      api.listModules().catch(() => []),
      api.getActiveThemeModule().catch(() => null),
    ]);
    setModules(list);
    setActiveThemeMod(activeTheme);
    if (activeTheme) {
      applyThemeModuleStyle(activeTheme, currentFont || settings.customFontFamily);
    }
  };

  useEffect(() => {
    api.getPlayerState().then(setPlayer).catch(() => {});
    refreshLibrary();
    api
      .getSettings()
      .then(async (s) => {
        setSettings(s);
        document.documentElement.style.setProperty("--font-family", s.customFontFamily);
        const activeTheme = await api.getActiveThemeModule().catch(() => null);
        const modList = await api.listModules().catch(() => []);
        setModules(modList);
        setActiveThemeMod(activeTheme);
        if (activeTheme) {
          applyThemeModuleStyle(activeTheme, s.customFontFamily);
        } else if (s.matchWallpaperPalette && s.wallpaperPath && !s.wallpaperIsVideo) {
          const palette = await api.extractWallpaperPalette(s.wallpaperPath).catch(() => null);
          if (palette) applyPalette(palette);
        }
      })
      .catch(() => {});

    const unlistenPlayer = listen<PlayerState>("player-state", (e) => {
      setPlayer(e.payload);
    });
    const unlistenDownloads = listen<DownloadItem[]>("downloads-updated", (e) => {
      setDownloads(e.payload);
      api.getDownloadedTracks().then(setDownloadedTracks).catch(() => {});
    });

    return () => {
      unlistenPlayer.then((f) => f());
      unlistenDownloads.then((f) => f());
    };
  }, []);

  useEffect(() => {
    const track = player.currentTrack;
    if (!track) {
      setLyrics(null);
      return;
    }
    setLyricsStatus("Fetching synced lyrics...");
    api
      .getLyrics(track)
      .then((data) => {
        setLyrics(data);
        setLyricsStatus("");
      })
      .catch(() => {
        setLyrics(null);
        setLyricsStatus("No lyrics found for this track.");
      });
  }, [player.currentTrack?.id]);

  const activeLyricIndex = useMemo(() => {
    if (!lyrics || !lyrics.synced || lyrics.lines.length === 0) return -1;
    const posMs = player.positionSecs * 1000 + lyrics.offsetMs;
    let idx = -1;
    for (let i = 0; i < lyrics.lines.length; i++) {
      if (lyrics.lines[i].timeMs <= posMs) idx = i;
      else break;
    }
    return idx;
  }, [lyrics, player.positionSecs]);

  const handleSearch = async (e?: React.FormEvent) => {
    e?.preventDefault();
    if (!query.trim()) return;
    setSearching(true);
    setSearchError(null);
    try {
      const res = await api.searchTracks(query.trim(), source);
      setSearchResults(res);
    } catch (err) {
      setSearchError(String(err));
    } finally {
      setSearching(false);
    }
  };

  const handlePlay = async (track: Track, list?: Track[]) => {
    try {
      const st = await api.playTrack(track, list);
      setPlayer(st);
      api.getRecentTracks(24).then(setRecentTracks).catch(() => {});
    } catch (err) {
      console.error(err);
    }
  };

  const handleToggleLike = async (track: Track) => {
    await api.toggleLikeTrack(track);
    refreshLibrary();
  };

  const handleHideTrack = async (track: Track) => {
    await api.hideTrack(track);
    setSearchResults((prev) => prev.filter((t) => t.id !== track.id));
    refreshLibrary();
    if (player.currentTrack?.id === track.id) {
      api.nextTrack().catch(() => {});
    }
  };

  const handlePickWallpaper = async () => {
    const path = await api.pickMediaFile("Choose Wallpaper (Image or Video)", [
      "png",
      "jpg",
      "jpeg",
      "webp",
      "mp4",
      "webm",
    ]);
    if (!path) return;
    const isVid = isVideoPath(path);
    const updated: AppSettings = {
      ...settings,
      wallpaperPath: path,
      wallpaperIsVideo: isVid,
    };
    setSettings(updated);
    await api.saveSettings(updated);
    if (!activeThemeMod && !isVid && updated.matchWallpaperPalette) {
      const palette = await api.extractWallpaperPalette(path).catch(() => null);
      if (palette) applyPalette(palette);
    }
  };

  const handlePickCustomCover = async (aspect: "1x1" | "3x4") => {
    const track = player.currentTrack;
    if (!track) return;
    const path = await api.pickMediaFile(`Pick ${aspect} Animated/Static Cover`, [
      "mp4",
      "webm",
      "mov",
      "mkv",
      "gif",
      "webp",
      "png",
      "jpg",
      "jpeg",
    ]);
    if (!path) return;
    await api.setCustomCover(track, aspect, path);
    const updatedTrack: Track = {
      ...track,
      customCover1x1: aspect === "1x1" ? path : track.customCover1x1,
      customCover3x4: aspect === "3x4" ? path : track.customCover3x4,
    };
    setPlayer((prev) => ({ ...prev, currentTrack: updatedTrack }));
    refreshLibrary();
  };

  const handleUpdateSettings = async (patch: Partial<AppSettings>) => {
    const updated = { ...settings, ...patch };
    setSettings(updated);
    document.documentElement.style.setProperty("--font-family", updated.customFontFamily);
    await api.saveSettings(updated);
  };

  const handleInstallModuleUrl = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!moduleUrlInput.trim()) return;
    setInstallingModule(true);
    setModuleStatus(null);
    try {
      const installed = await api.installModuleFromUrl(moduleUrlInput.trim());
      setModuleUrlInput("");
      setModuleStatus(`Installed ${installed.kind} module "${installed.name}" v${installed.version}`);
      await refreshModules();
    } catch (err) {
      setModuleStatus(`Error: ${String(err)}`);
    } finally {
      setInstallingModule(false);
    }
  };

  const handleInstallModuleFile = async () => {
    const path = await api.pickMediaFile("Import Module JSON or ZIP", ["json", "zip"]);
    if (!path) return;
    setModuleStatus(null);
    try {
      const installed = await api.installModuleFromFile(path);
      setModuleStatus(`Imported ${installed.kind} module "${installed.name}" v${installed.version}`);
      await refreshModules();
    } catch (err) {
      setModuleStatus(`Error: ${String(err)}`);
    }
  };

  const handleInstallStoreModule = async (item: StoreFeedModule) => {
    setInstallingStoreId(item.id);
    setModuleStatus(null);
    try {
      const installed = await api.installStoreModule(item);
      const note = installed.androidOnlyCode
        ? " (note: Android DEX/Compose code cannot run on Linux; extracted look/theme assets if present)"
        : installed.kind === "theme"
          ? " — switch to Installed & Links to apply it."
          : " — now available in Search!";
      setModuleStatus(`Installed "${installed.name}" v${installed.version}${note}`);
      await refreshModules();
    } catch (err) {
      setModuleStatus(`Store install error (${item.name}): ${String(err)}`);
    } finally {
      setInstallingStoreId(null);
    }
  };

  const handleActivateTheme = async (id: string | null) => {
    const active = await api.activateThemeModule(id);
    setActiveThemeMod(active);
    applyThemeModuleStyle(active, settings.customFontFamily);
    if (!active && settings.matchWallpaperPalette && settings.wallpaperPath && !settings.wallpaperIsVideo) {
      const palette = await api.extractWallpaperPalette(settings.wallpaperPath).catch(() => null);
      if (palette) applyPalette(palette);
    }
  };

  const handleAdjustLyricsOffset = async (deltaMs: number) => {
    if (!lyrics || !player.currentTrack) return;
    const nextOffset = lyrics.offsetMs + deltaMs;
    setLyrics({ ...lyrics, offsetMs: nextOffset });
    await api.saveLyricsOverride(player.currentTrack.id, nextOffset);
  };

  const cycleRepeat = async () => {
    const next =
      player.repeatMode === "off" ? "all" : player.repeatMode === "all" ? "one" : "off";
    const st = await api.setRepeatMode(next);
    setPlayer(st);
  };

  const sourceLabel = (s: SourceProvider): string => {
    if (s === "youtube") return "YT Music";
    if (s === "monochrome") return "FLAC";
    if (s === "soundcloud") return "SoundCloud";
    if (s === "local") return "Local";
    const modId = s.replace(/^module:/, "");
    const found = modules.find((m) => m.id === modId);
    return found?.source?.badge || found?.name || modId;
  };

  const renderCoverMedia = (track: Track | null, prefer3x4: boolean) => {
    if (!track) return null;
    const custom = prefer3x4
      ? track.customCover3x4 || track.customCover1x1
      : track.customCover1x1 || track.customCover3x4;
    if (custom) {
      const url = api.toAssetUrl(custom);
      if (url && isVideoPath(custom)) {
        return <video src={url} autoPlay loop muted playsInline />;
      }
      if (url) {
        return <img src={url} alt={track.title} />;
      }
    }
    if (track.thumbnailUrl) {
      return <img src={track.thumbnailUrl} alt={track.title} />;
    }
    return null;
  };

  const renderTrackRow = (track: Track, list: Track[], showUnhide = false) => (
    <div key={track.id} className="track-row" onClick={() => handlePlay(track, list)}>
      <img
        className="track-thumb"
        src={track.thumbnailUrl || ""}
        alt=""
        onError={(e) => {
          (e.currentTarget as HTMLImageElement).style.visibility = "hidden";
        }}
      />
      <div className="track-meta">
        <div className="track-title">
          {track.title}
          <span className="badge">{sourceLabel(track.source)}</span>
        </div>
        <div className="track-sub">
          {track.artist}
          {track.album ? ` · ${track.album}` : ""}
          {track.durationSecs > 0 ? ` · ${formatTime(track.durationSecs)}` : ""}
        </div>
      </div>
      <div className="track-actions" onClick={(e) => e.stopPropagation()}>
        <button
          className={`icon-btn ${likedIds.has(track.id) ? "active" : ""}`}
          title="Like"
          onClick={() => handleToggleLike(track)}
        >
          <Heart size={18} fill={likedIds.has(track.id) ? "currentColor" : "none"} />
        </button>
        <button
          className="icon-btn"
          title="Download offline"
          onClick={() => api.enqueueDownload(track)}
        >
          <Download size={18} />
        </button>
        {showUnhide ? (
          <button
            className="btn"
            onClick={async () => {
              await api.unhideTrack(track.id);
              refreshLibrary();
            }}
          >
            Unhide
          </button>
        ) : (
          <button
            className="icon-btn"
            title="Don't recommend (Hide)"
            onClick={() => handleHideTrack(track)}
          >
            <EyeOff size={18} />
          </button>
        )}
      </div>
    </div>
  );

  const themeWallpaperPath = activeThemeMod?.theme?.wallpaperFile || null;
  const themeWallpaperRemote = activeThemeMod?.theme?.wallpaperUrl || null;
  const wallpaperUrl =
    (themeWallpaperPath ? api.toAssetUrl(themeWallpaperPath) : null) ||
    themeWallpaperRemote ||
    api.toAssetUrl(settings.wallpaperPath);
  const wallpaperIsVideo = themeWallpaperPath
    ? isVideoPath(themeWallpaperPath)
    : themeWallpaperRemote
      ? isVideoPath(themeWallpaperRemote)
      : settings.wallpaperIsVideo;

  return (
    <div className="app-shell">
      {wallpaperUrl && (
        <div className="wallpaper-layer">
          {wallpaperIsVideo ? (
            <video className="wallpaper-media" src={wallpaperUrl} autoPlay loop muted playsInline />
          ) : (
            <img className="wallpaper-media" src={wallpaperUrl} alt="" />
          )}
        </div>
      )}
      {!settings.hideTopGlow && <div className="top-glow" />}
      {!settings.hideBottomFade && <div className="bottom-fade" />}

      <aside className="sidebar">
        <div className="brand">
          <div className="brand-dot" />
          <h1>Mochy</h1>
          <span>Linux</span>
        </div>

        <button className={`nav-btn ${tab === "home" ? "active" : ""}`} onClick={() => setTab("home")}>
          <Home size={19} />
          <span className="nav-label">Home</span>
        </button>
        <button className={`nav-btn ${tab === "search" ? "active" : ""}`} onClick={() => setTab("search")}>
          <Search size={19} />
          <span className="nav-label">Search</span>
        </button>
        <button className={`nav-btn ${tab === "library" ? "active" : ""}`} onClick={() => setTab("library")}>
          <Library size={19} />
          <span className="nav-label">Library</span>
        </button>
        <button className={`nav-btn ${tab === "lyrics" ? "active" : ""}`} onClick={() => setTab("lyrics")}>
          <Mic2 size={19} />
          <span className="nav-label">Lyrics</span>
        </button>
        <button className={`nav-btn ${tab === "modules" ? "active" : ""}`} onClick={() => setTab("modules")}>
          <Blocks size={19} />
          <span className="nav-label">Modules</span>
        </button>
        <button className={`nav-btn ${tab === "settings" ? "active" : ""}`} onClick={() => setTab("settings")}>
          <SettingsIcon size={19} />
          <span className="nav-label">Settings</span>
        </button>
      </aside>

      <main className="main-content">
        {tab === "home" && (
          <div>
            <div className="section-header">
              <h2>Recently Played</h2>
              <button className="btn" onClick={() => setTab("search")}>
                <Search size={16} /> Explore Music
              </button>
            </div>
            {recentTracks.length === 0 ? (
              <div className="card">
                <h3>Welcome to Mochy Linux</h3>
                <p style={{ color: "var(--text-secondary)", lineHeight: 1.6 }}>
                  Native Rust + Tauri v2 port inspired by Mochy Music &amp; Mochy Ext. Head to{" "}
                  <strong>Search</strong> to stream from YouTube Music, Monochrome FLAC, SoundCloud,
                  or custom link-based <strong>Modules</strong>.
                </p>
              </div>
            ) : (
              <div className="track-list">
                {recentTracks.map((t) => renderTrackRow(t, recentTracks))}
              </div>
            )}
          </div>
        )}

        {tab === "search" && (
          <div>
            <div className="section-header">
              <h2>Search</h2>
            </div>
            <div className="pill-row">
              {(["youtube", "monochrome", "soundcloud"] as SourceProvider[]).map((p) => (
                <button
                  key={p}
                  className={`pill ${source === p ? "active" : ""}`}
                  onClick={() => setSource(p)}
                >
                  {p === "youtube" ? "YouTube Music" : p === "monochrome" ? "Monochrome FLAC" : "SoundCloud"}
                </button>
              ))}
              {enabledSourceModules.map((m) => {
                const key = `module:${m.id}` as SourceProvider;
                return (
                  <button
                    key={key}
                    className={`pill ${source === key ? "active" : ""}`}
                    onClick={() => setSource(key)}
                  >
                    {m.name}
                  </button>
                );
              })}
            </div>
            <form className="search-bar" onSubmit={handleSearch}>
              <input
                className="input"
                placeholder={`Search ${sourceLabel(source)}...`}
                value={query}
                onChange={(e) => setQuery(e.target.value)}
              />
              <button className="btn primary" type="submit" disabled={searching}>
                {searching ? "Searching..." : "Search"}
              </button>
            </form>
            {searchError && (
              <div className="card" style={{ borderColor: "#f38ba8" }}>
                {searchError}
              </div>
            )}
            <div className="track-list">
              {searchResults.map((t) => renderTrackRow(t, searchResults))}
            </div>
          </div>
        )}

        {tab === "library" && (
          <div>
            <div className="section-header">
              <h2>Library</h2>
            </div>
            <div className="pill-row">
              <button className={`pill ${libTab === "liked" ? "active" : ""}`} onClick={() => setLibTab("liked")}>
                Liked ({likedTracks.length})
              </button>
              <button className={`pill ${libTab === "playlists" ? "active" : ""}`} onClick={() => setLibTab("playlists")}>
                Playlists ({playlists.length})
              </button>
              <button className={`pill ${libTab === "downloads" ? "active" : ""}`} onClick={() => setLibTab("downloads")}>
                Downloads ({downloadedTracks.length})
              </button>
              <button className={`pill ${libTab === "hidden" ? "active" : ""}`} onClick={() => setLibTab("hidden")}>
                Hidden ({hiddenTracks.length})
              </button>
            </div>

            {libTab === "liked" && (
              <div className="track-list">{likedTracks.map((t) => renderTrackRow(t, likedTracks))}</div>
            )}

            {libTab === "playlists" && (
              <div>
                <div className="search-bar">
                  <input
                    className="input"
                    placeholder="New playlist name..."
                    value={newPlaylistName}
                    onChange={(e) => setNewPlaylistName(e.target.value)}
                  />
                  <button
                    className="btn primary"
                    onClick={async () => {
                      if (!newPlaylistName.trim()) return;
                      await api.createPlaylist(newPlaylistName.trim());
                      setNewPlaylistName("");
                      refreshLibrary();
                    }}
                  >
                    <Plus size={16} /> Create
                  </button>
                </div>
                <div className="pill-row">
                  {playlists.map((pl) => (
                    <button
                      key={pl.id}
                      className={`pill ${selectedPlaylist?.id === pl.id ? "active" : ""}`}
                      onClick={async () => {
                        setSelectedPlaylist(pl);
                        const tracks = await api.getPlaylistTracks(pl.id);
                        setPlaylistTracks(tracks);
                      }}
                    >
                      {pl.name} ({pl.trackCount})
                    </button>
                  ))}
                </div>
                {selectedPlaylist && (
                  <div className="track-list">
                    {playlistTracks.map((t) => renderTrackRow(t, playlistTracks))}
                  </div>
                )}
              </div>
            )}

            {libTab === "downloads" && (
              <div>
                {downloads.some((d) => d.status === "downloading" || d.status === "queued") && (
                  <div className="card">
                    <div className="section-header" style={{ marginBottom: 8 }}>
                      <h3>Active Downloads</h3>
                      <button className="btn" onClick={() => api.cancelActiveDownloads()}>
                        Cancel Active
                      </button>
                    </div>
                    {downloads
                      .filter((d) => d.status === "downloading" || d.status === "queued")
                      .map((d) => (
                        <div key={d.trackId} className="setting-row">
                          <span>
                            {d.title} — {d.artist}
                          </span>
                          <span className="badge">{d.status}</span>
                        </div>
                      ))}
                  </div>
                )}
                <div className="track-list">
                  {downloadedTracks.map((t) => renderTrackRow(t, downloadedTracks))}
                </div>
              </div>
            )}

            {libTab === "hidden" && (
              <div className="track-list">
                {hiddenTracks.map((t) => renderTrackRow(t, hiddenTracks, true))}
              </div>
            )}
          </div>
        )}

        {tab === "lyrics" && (
          <div>
            <div className="section-header">
              <h2>
                Lyrics {lyrics?.provider && <span className="badge">{lyrics.provider}</span>}
              </h2>
              {lyrics && (
                <div className="controls-row">
                  <button className="btn" onClick={() => handleAdjustLyricsOffset(-250)}>
                    -250ms
                  </button>
                  <span style={{ fontSize: 13, color: "var(--text-secondary)" }}>
                    Offset: {lyrics.offsetMs}ms
                  </span>
                  <button className="btn" onClick={() => handleAdjustLyricsOffset(250)}>
                    +250ms
                  </button>
                </div>
              )}
            </div>
            {lyrics?.synced ? (
              <div className="lyrics-container">
                {lyrics.lines.map((line, idx) => (
                  <div
                    key={`${line.timeMs}-${idx}`}
                    className={`lyric-line ${idx === activeLyricIndex ? "active" : ""}`}
                    onClick={() => api.seekTo(Math.max(0, (line.timeMs - lyrics.offsetMs) / 1000))}
                  >
                    {line.text || "♪"}
                  </div>
                ))}
              </div>
            ) : lyrics?.plain ? (
              <div className="card" style={{ whiteSpace: "pre-wrap", lineHeight: 1.7 }}>
                {lyrics.plain}
              </div>
            ) : (
              <div className="card" style={{ color: "var(--text-secondary)" }}>
                {lyricsStatus || "Play a song to view synced lyrics."}
              </div>
            )}
          </div>
        )}

        {tab === "modules" && (
          <div>
            <div className="section-header">
              <h2>Modules</h2>
              <div className="controls-row">
                {modulesSubTab === "store" && (
                  <button className="btn" onClick={loadStoreCatalog} disabled={storeLoading}>
                    <RefreshCw size={16} /> {storeLoading ? "Refreshing..." : "Refresh Store"}
                  </button>
                )}
                <button className="btn" onClick={handleInstallModuleFile}>
                  <FileUp size={16} /> Import JSON / ZIP
                </button>
              </div>
            </div>

            <div className="pill-row">
              <button
                className={`pill ${modulesSubTab === "store" ? "active" : ""}`}
                onClick={() => setModulesSubTab("store")}
              >
                <Store size={14} style={{ marginRight: 6, verticalAlign: -2 }} />
                Mochy Ext Store {storeCatalog ? `(${storeCatalog.modules.length})` : ""}
              </button>
              <button
                className={`pill ${modulesSubTab === "installed" ? "active" : ""}`}
                onClick={() => setModulesSubTab("installed")}
              >
                Installed &amp; Links ({modules.length})
              </button>
            </div>

            {moduleStatus && (
              <div className="card" style={{ borderColor: "var(--accent)", padding: "12px 16px" }}>
                <div className="track-sub" style={{ color: "var(--text-primary)", marginTop: 0 }}>
                  {moduleStatus}
                </div>
              </div>
            )}

            {modulesSubTab === "store" && (
              <div>
                <div className="search-bar">
                  <input
                    className="input"
                    placeholder="Search Mochy Ext Module Store..."
                    value={storeQuery}
                    onChange={(e) => setStoreQuery(e.target.value)}
                  />
                  <select
                    className="input"
                    style={{ flex: "0 0 185px" }}
                    value={storeSort}
                    onChange={(e) => setStoreSort(e.target.value as StoreSort)}
                  >
                    <option value="featured">Featured</option>
                    <option value="downloads">Most downloaded</option>
                    <option value="updated">Recently updated</option>
                    <option value="az">A – Z</option>
                  </select>
                </div>

                {storeCatalog && (
                  <div className="pill-row">
                    <button
                      className={`pill ${storeCategory === "all" ? "active" : ""}`}
                      onClick={() => setStoreCategory("all")}
                    >
                      All
                    </button>
                    {storeCatalog.categories.map((cat) => (
                      <button
                        key={cat}
                        className={`pill ${storeCategory === cat ? "active" : ""}`}
                        onClick={() => setStoreCategory(cat)}
                      >
                        {cat}
                      </button>
                    ))}
                  </div>
                )}

                {storeError && (
                  <div className="card" style={{ borderColor: "#f38ba8" }}>
                    Failed to load Mochy Ext Store: {storeError}
                  </div>
                )}

                {storeLoading && !storeCatalog ? (
                  <div className="card" style={{ color: "var(--text-secondary)" }}>
                    Loading live catalog from Mochy Ext Module Store...
                  </div>
                ) : (
                  <div className="store-grid">
                    {filteredStoreModules.map((item) => {
                      const effectiveId = item.moduleId || item.id;
                      const isInstalled =
                        installedModuleIds.has(effectiveId) || installedModuleIds.has(item.id);
                      const isInstalling = installingStoreId === item.id;
                      const cannotInstall =
                        (item.locked || item.paid) && !item.zipUrl && !item.link;
                      return (
                        <div key={item.id} className="store-card">
                          {item.banner ? (
                            <img className="store-banner" src={item.banner} alt="" />
                          ) : (
                            <div className="store-banner-fallback">
                              <Blocks size={30} />
                            </div>
                          )}
                          <div className="store-card-body">
                            <div className="store-card-head">
                              {item.icon && (
                                <img className="store-icon" src={item.icon} alt="" />
                              )}
                              <div className="track-meta">
                                <div className="track-title">
                                  {item.name}
                                  <span className="badge">{item.install || item.kind}</span>
                                </div>
                                <div className="track-sub">
                                  {item.author ? `by ${item.author}` : "Community"}
                                  {item.version ? ` · v${item.version}` : ""}
                                </div>
                              </div>
                            </div>
                            <div className="store-desc">
                              {item.description || "Mochy Ext Store module."}
                            </div>
                            <div className="store-card-footer">
                              <span className="track-sub" style={{ marginTop: 0 }}>
                                {item.downloads.toLocaleString()} downloads · {item.kind}
                              </span>
                              <button
                                className={`btn ${isInstalled ? "" : "primary"}`}
                                disabled={isInstalling || cannotInstall}
                                onClick={() => handleInstallStoreModule(item)}
                              >
                                {isInstalling ? (
                                  "Installing..."
                                ) : isInstalled ? (
                                  <>
                                    <Check size={14} /> Reinstall
                                  </>
                                ) : cannotInstall ? (
                                  "Locked"
                                ) : (
                                  "Get"
                                )}
                              </button>
                            </div>
                          </div>
                        </div>
                      );
                    })}
                  </div>
                )}
              </div>
            )}

            {modulesSubTab === "installed" && (
              <div>
                <div className="card">
                  <h3>Install Mochy WebModule, Store ZIP, or Custom JSON from Link</h3>
                  <form
                    className="search-bar"
                    onSubmit={handleInstallModuleUrl}
                    style={{ marginBottom: 8 }}
                  >
                    <input
                      className="input"
                      placeholder="https://nct.s1ncx.site  or  https://.../module.zip  or  .../module.json"
                      value={moduleUrlInput}
                      onChange={(e) => setModuleUrlInput(e.target.value)}
                    />
                    <button className="btn primary" type="submit" disabled={installingModule}>
                      <Link2 size={16} /> {installingModule ? "Installing..." : "Install Link"}
                    </button>
                  </form>
                </div>

                <div className="card">
                  <div className="section-header" style={{ marginBottom: 8 }}>
                    <h3>Theme Modules ({themeModules.length})</h3>
                    {activeThemeMod && (
                      <button className="btn" onClick={() => handleActivateTheme(null)}>
                        Reset to Default Theme
                      </button>
                    )}
                  </div>
                  {themeModules.length === 0 ? (
                    <p className="track-sub">
                      No theme modules installed yet. Browse the <strong>Mochy Ext Store</strong>{" "}
                      tab or paste a theme link above.
                    </p>
                  ) : (
                    themeModules.map((m) => (
                      <div key={m.id} className="setting-row">
                        <div>
                          <strong>{m.name}</strong> <span className="badge">v{m.version}</span>
                          {m.androidOnlyCode && (
                            <span
                              className="badge"
                              style={{ background: "rgba(243, 139, 168, 0.2)", color: "#f38ba8" }}
                            >
                              Android DEX
                            </span>
                          )}
                          <div className="track-sub">
                            by {m.author}
                            {m.description ? ` · ${m.description}` : ""}
                          </div>
                        </div>
                        <div className="controls-row">
                          <button
                            className={`btn ${activeThemeMod?.id === m.id ? "primary" : ""}`}
                            onClick={() =>
                              handleActivateTheme(activeThemeMod?.id === m.id ? null : m.id)
                            }
                          >
                            {activeThemeMod?.id === m.id ? "Active" : "Apply"}
                          </button>
                          <button
                            className="icon-btn"
                            title="Remove module"
                            onClick={async () => {
                              await api.removeModule(m.id);
                              if (activeThemeMod?.id === m.id) {
                                setActiveThemeMod(null);
                                applyThemeModuleStyle(null, settings.customFontFamily);
                              }
                              refreshModules();
                            }}
                          >
                            <Trash2 size={16} />
                          </button>
                        </div>
                      </div>
                    ))
                  )}
                </div>

                <div className="card">
                  <h3>Source Provider Modules ({modules.filter((m) => m.kind === "source").length})</h3>
                  {modules.filter((m) => m.kind === "source").length === 0 ? (
                    <p className="track-sub">
                      No source provider modules installed yet. Install one from the{" "}
                      <strong>Mochy Ext Store</strong> (e.g. Link WebModules) or paste a module
                      URL above — enabled sources appear in <strong>Search</strong> automatically.
                    </p>
                  ) : (
                    modules
                      .filter((m) => m.kind === "source")
                      .map((m) => (
                        <div key={m.id} className="setting-row">
                          <div>
                            <strong>{m.name}</strong>{" "}
                            <span className="badge">{m.source?.badge || "Source"}</span>
                            {m.source?.hasLyrics && <span className="badge">Lyrics</span>}
                            <div className="track-sub">
                              by {m.author} · v{m.version}
                              {m.description ? ` · ${m.description}` : ""}
                            </div>
                          </div>
                          <div className="controls-row">
                            <input
                              type="checkbox"
                              checked={m.enabled}
                              onChange={async (e) => {
                                await api.toggleModule(m.id, e.target.checked);
                                refreshModules();
                              }}
                            />
                            <button
                              className="icon-btn"
                              title="Remove module"
                              onClick={async () => {
                                await api.removeModule(m.id);
                                refreshModules();
                              }}
                            >
                              <Trash2 size={16} />
                            </button>
                          </div>
                        </div>
                      ))
                  )}
                </div>
              </div>
            )}
          </div>
        )}

        {tab === "settings" && (
          <div>
            <div className="section-header">
              <h2>Settings</h2>
            </div>

            <div className="card">
              <h3>Customisation &amp; Wallpaper Theme</h3>
              <div className="setting-row">
                <div>
                  <strong>Wallpaper / Live Video Background</strong>
                  <div className="track-sub">{settings.wallpaperPath || "None selected"}</div>
                </div>
                <div className="controls-row">
                  <button className="btn primary" onClick={handlePickWallpaper}>
                    <ImageIcon size={16} /> Pick File
                  </button>
                  {settings.wallpaperPath && (
                    <button
                      className="btn"
                      onClick={() =>
                        handleUpdateSettings({ wallpaperPath: null, wallpaperIsVideo: false })
                      }
                    >
                      Clear
                    </button>
                  )}
                </div>
              </div>
              <div className="setting-row">
                <span>Match UI palette to wallpaper</span>
                <input
                  type="checkbox"
                  checked={settings.matchWallpaperPalette}
                  onChange={(e) => handleUpdateSettings({ matchWallpaperPalette: e.target.checked })}
                />
              </div>
              <div className="setting-row">
                <span>3:4 tall animated album art in Expanded Player</span>
                <input
                  type="checkbox"
                  checked={settings.animatedCover3x4}
                  onChange={(e) => handleUpdateSettings({ animatedCover3x4: e.target.checked })}
                />
              </div>
              <div className="setting-row">
                <span>Hide top cover glow</span>
                <input
                  type="checkbox"
                  checked={settings.hideTopGlow}
                  onChange={(e) => handleUpdateSettings({ hideTopGlow: e.target.checked })}
                />
              </div>
              <div className="setting-row">
                <span>Hide bottom dark fade</span>
                <input
                  type="checkbox"
                  checked={settings.hideBottomFade}
                  onChange={(e) => handleUpdateSettings({ hideBottomFade: e.target.checked })}
                />
              </div>
              <div className="setting-row">
                <span>Font family</span>
                <input
                  className="input"
                  style={{ maxWidth: 280 }}
                  value={settings.customFontFamily}
                  onChange={(e) => handleUpdateSettings({ customFontFamily: e.target.value })}
                />
              </div>
            </div>

            <div className="card">
              <h3>Sources &amp; Scrobbling (Last.fm / ListenBrainz)</h3>
              <div className="setting-row">
                <span>Monochrome FLAC API URL</span>
                <input
                  className="input"
                  style={{ maxWidth: 320 }}
                  value={settings.monochromeApiUrl}
                  onChange={(e) => handleUpdateSettings({ monochromeApiUrl: e.target.value })}
                />
              </div>
              <div className="setting-row">
                <span>Enable Scrobbling</span>
                <input
                  type="checkbox"
                  checked={settings.scrobbleEnabled}
                  onChange={(e) => handleUpdateSettings({ scrobbleEnabled: e.target.checked })}
                />
              </div>
              <div className="setting-row">
                <span>Last.fm API Key</span>
                <input
                  className="input"
                  style={{ maxWidth: 320 }}
                  value={settings.lastfmApiKey}
                  onChange={(e) => handleUpdateSettings({ lastfmApiKey: e.target.value })}
                />
              </div>
              <div className="setting-row">
                <span>Last.fm Shared Secret</span>
                <input
                  className="input"
                  type="password"
                  style={{ maxWidth: 320 }}
                  value={settings.lastfmApiSecret}
                  onChange={(e) => handleUpdateSettings({ lastfmApiSecret: e.target.value })}
                />
              </div>
              <div className="setting-row">
                <span>Last.fm Session Key</span>
                <input
                  className="input"
                  type="password"
                  style={{ maxWidth: 320 }}
                  value={settings.lastfmSessionKey}
                  onChange={(e) => handleUpdateSettings({ lastfmSessionKey: e.target.value })}
                />
              </div>
              <div className="setting-row">
                <span>ListenBrainz User Token</span>
                <input
                  className="input"
                  type="password"
                  style={{ maxWidth: 320 }}
                  value={settings.listenbrainzToken}
                  onChange={(e) => handleUpdateSettings({ listenbrainzToken: e.target.value })}
                />
              </div>
            </div>

            <div className="card">
              <h3>Discord Rich Presence (Native Linux IPC)</h3>
              <div className="setting-row">
                <div>
                  <strong>Enable Discord Rich Presence</strong>
                  <div className="track-sub">
                    Works automatically with Discord, Vesktop, ArmCord, or Equibop on Linux.
                    {discordStatus ? ` Status: ${discordStatus}` : ""}
                  </div>
                </div>
                <input
                  type="checkbox"
                  checked={settings.discordRpcEnabled}
                  onChange={async (e) => {
                    await handleUpdateSettings({ discordRpcEnabled: e.target.checked });
                    api.syncDiscordPresence().catch(() => {});
                    api.getDiscordStatus().then(setDiscordStatus).catch(() => {});
                  }}
                />
              </div>
              <div className="setting-row">
                <span>Discord Application ID</span>
                <input
                  className="input"
                  style={{ maxWidth: 320 }}
                  value={settings.discordAppId}
                  onChange={(e) => handleUpdateSettings({ discordAppId: e.target.value })}
                />
              </div>
              <div className="setting-row">
                <span>Test / Refresh IPC Connection</span>
                <button
                  className="btn"
                  onClick={async () => {
                    await api.syncDiscordPresence().catch(() => {});
                    const st = await api.getDiscordStatus().catch((e) => String(e));
                    setDiscordStatus(st);
                  }}
                >
                  Check Status
                </button>
              </div>
            </div>

            <div className="card">
              <h3>Google Drive &amp; Local Backup</h3>
              <div className="setting-row">
                <div>
                  <strong>Google Account</strong>
                  <div className="track-sub">
                    {settings.gdriveEmail
                      ? `Connected as ${settings.gdriveEmail}`
                      : "Enter a Google Cloud OAuth Desktop Client ID below, then sign in."}
                  </div>
                </div>
                <div className="controls-row">
                  <button
                    className="btn primary"
                    disabled={driveBusy}
                    onClick={async () => {
                      setDriveBusy(true);
                      setDriveStatus("Opening browser for Google sign-in...");
                      try {
                        const updated = await api.signInGdrive();
                        setSettings(updated);
                        setDriveStatus(`Signed in as ${updated.gdriveEmail || "Google user"}`);
                      } catch (err) {
                        setDriveStatus(`Error: ${String(err)}`);
                      } finally {
                        setDriveBusy(false);
                      }
                    }}
                  >
                    {settings.gdriveEmail ? "Reconnect Google" : "Sign in with Google"}
                  </button>
                  {settings.gdriveEmail && (
                    <button
                      className="btn"
                      onClick={() =>
                        handleUpdateSettings({
                          gdriveAccessToken: "",
                          gdriveRefreshToken: "",
                          gdriveExpiresAt: 0,
                          gdriveEmail: "",
                        })
                      }
                    >
                      Sign out
                    </button>
                  )}
                </div>
              </div>

              <div className="setting-row">
                <span>Google OAuth Desktop Client ID</span>
                <input
                  className="input"
                  style={{ maxWidth: 320 }}
                  placeholder="xxxx.apps.googleusercontent.com"
                  value={settings.gdriveClientId}
                  onChange={(e) => handleUpdateSettings({ gdriveClientId: e.target.value })}
                />
              </div>
              <div className="setting-row">
                <span>Google OAuth Client Secret (optional)</span>
                <input
                  className="input"
                  type="password"
                  style={{ maxWidth: 320 }}
                  value={settings.gdriveClientSecret}
                  onChange={(e) => handleUpdateSettings({ gdriveClientSecret: e.target.value })}
                />
              </div>

              <div className="setting-row">
                <span>Cloud Backup Actions</span>
                <div className="controls-row">
                  <button
                    className="btn primary"
                    disabled={driveBusy || !settings.gdriveEmail}
                    onClick={async () => {
                      setDriveBusy(true);
                      setDriveStatus("Uploading backup to Google Drive...");
                      try {
                        const item = await api.backupToGdrive();
                        setDriveStatus(`Uploaded ${item.name}`);
                        const list = await api.listGdriveBackups();
                        setDriveBackups(list);
                      } catch (err) {
                        setDriveStatus(`Error: ${String(err)}`);
                      } finally {
                        setDriveBusy(false);
                      }
                    }}
                  >
                    Backup Now
                  </button>
                  <button
                    className="btn"
                    disabled={driveBusy || !settings.gdriveEmail}
                    onClick={async () => {
                      setDriveBusy(true);
                      try {
                        const list = await api.listGdriveBackups();
                        setDriveBackups(list);
                        setDriveStatus(`Found ${list.length} backup(s) in Google Drive`);
                      } catch (err) {
                        setDriveStatus(`Error: ${String(err)}`);
                      } finally {
                        setDriveBusy(false);
                      }
                    }}
                  >
                    List Backups
                  </button>
                  <button
                    className="btn"
                    onClick={async () => {
                      const path = await api.pickMediaFile("Restore Local Backup ZIP", ["zip"]);
                      if (!path) return;
                      try {
                        const msg = await api.restoreLocalBackup(path);
                        setDriveStatus(msg);
                      } catch (err) {
                        setDriveStatus(`Error: ${String(err)}`);
                      }
                    }}
                  >
                    Restore Local ZIP
                  </button>
                </div>
              </div>

              {driveStatus && (
                <div className="track-sub" style={{ color: "var(--accent)", marginTop: 8 }}>
                  {driveStatus}
                </div>
              )}

              {driveBackups.length > 0 && (
                <div style={{ marginTop: 10 }}>
                  {driveBackups.map((b) => (
                    <div key={b.id} className="setting-row">
                      <div>
                        <strong>{b.name}</strong>
                        <div className="track-sub">
                          {b.modifiedTime} · {(b.size / 1024).toFixed(1)} KB
                        </div>
                      </div>
                      <button
                        className="btn"
                        disabled={driveBusy}
                        onClick={async () => {
                          setDriveBusy(true);
                          setDriveStatus(`Restoring ${b.name}...`);
                          try {
                            const msg = await api.restoreFromGdrive(b.id);
                            setDriveStatus(msg);
                          } catch (err) {
                            setDriveStatus(`Error: ${String(err)}`);
                          } finally {
                            setDriveBusy(false);
                          }
                        }}
                      >
                        Restore
                      </button>
                    </div>
                  ))}
                </div>
              )}
            </div>

            <div className="card">
              <h3>About &amp; Credits (GPL-3.0)</h3>
              <p style={{ color: "var(--text-secondary)", fontSize: 13, lineHeight: 1.6 }}>
                <strong>Mochy Linux</strong> is a free, ad-free, open-source Linux ARM64/x86_64 port
                built with Rust + Tauri v2, inspired by{" "}
                <strong>Mochy Music</strong> (github.com/realidkroo/mochy-music) by realidkroo &amp;
                Keycii and <strong>Mochy Ext</strong>. Credits also to ViviMusic, Metrolist,
                SimpMusic, ArchiveTune, LRCLIB, Better Lyrics, and Monochrome Music.
              </p>
            </div>
          </div>
        )}
      </main>

      <footer className="player-bar">
        <div className="now-playing-mini" onClick={() => player.currentTrack && setExpanded(true)}>
          {renderCoverMedia(player.currentTrack, false)}
          <div className="track-meta">
            <div className="track-title">
              {player.currentTrack?.title || "Not Playing"}
            </div>
            <div className="track-sub">
              {player.loading
                ? "Resolving stream..."
                : player.error || player.currentTrack?.artist || "Select a track"}
            </div>
          </div>
        </div>

        <div className="player-center">
          <div className="controls-row">
            <button
              className={`icon-btn ${player.shuffle ? "active" : ""}`}
              onClick={() => api.toggleShuffle().then(setPlayer)}
            >
              <Shuffle size={18} />
            </button>
            <button className="icon-btn" onClick={() => api.prevTrack().then(setPlayer)}>
              <SkipBack size={20} />
            </button>
            <button
              className="play-fab"
              onClick={() => api.togglePlayPause().then(setPlayer)}
              disabled={!player.currentTrack}
            >
              {player.isPlaying ? <Pause size={20} /> : <Play size={20} />}
            </button>
            <button className="icon-btn" onClick={() => api.nextTrack().then(setPlayer)}>
              <SkipForward size={20} />
            </button>
            <button
              className={`icon-btn ${player.repeatMode !== "off" ? "active" : ""}`}
              onClick={cycleRepeat}
            >
              {player.repeatMode === "one" ? <Repeat1 size={18} /> : <Repeat size={18} />}
            </button>
          </div>
          <div className="seek-row">
            <span>{formatTime(player.positionSecs)}</span>
            <input
              className="seek-slider"
              type="range"
              min={0}
              max={Math.max(1, player.durationSecs)}
              step={0.5}
              value={Math.min(player.positionSecs, Math.max(1, player.durationSecs))}
              onChange={(e) => api.seekTo(Number(e.target.value)).then(setPlayer)}
            />
            <span>{formatTime(player.durationSecs)}</span>
          </div>
        </div>

        <div className="player-right">
          <Volume2 size={18} color="var(--text-secondary)" />
          <input
            type="range"
            min={0}
            max={100}
            value={player.volume}
            style={{ width: 96 }}
            onChange={(e) => api.setVolume(Number(e.target.value)).then(setPlayer)}
          />
          {player.currentTrack && (
            <button className="icon-btn" title="Expand Now Playing" onClick={() => setExpanded(true)}>
              <Maximize2 size={18} />
            </button>
          )}
        </div>
      </footer>

      {expanded && player.currentTrack && playerBundle && (
        <ModulePlayerView
          bundle={playerBundle}
          player={player}
          lyrics={lyrics}
          activeLyricIndex={activeLyricIndex}
          liked={likedIds.has(player.currentTrack.id)}
          onClose={() => setExpanded(false)}
          onTogglePlayPause={() => api.togglePlayPause().then(setPlayer)}
          onNext={() => api.nextTrack().then(setPlayer)}
          onPrev={() => api.prevTrack().then(setPlayer)}
          onSeek={(s) => api.seekTo(s).then(setPlayer)}
          onToggleLike={() => handleToggleLike(player.currentTrack!)}
          onToggleShuffle={() => api.toggleShuffle().then(setPlayer)}
          onCycleRepeat={cycleRepeat}
        />
      )}

      {expanded && player.currentTrack && !playerBundle && (
        <div className="expanded-overlay">
          <div>
            <div className={settings.animatedCover3x4 ? "cover-frame-3x4" : "cover-frame-1x1"}>
              {renderCoverMedia(player.currentTrack, settings.animatedCover3x4)}
            </div>
            <div className="controls-row" style={{ justifyContent: "center", marginTop: 18 }}>
              <button className="btn" onClick={() => handlePickCustomCover("1x1")}>
                Set 1:1 Cover
              </button>
              <button className="btn" onClick={() => handlePickCustomCover("3x4")}>
                Set 3:4 Cover
              </button>
            </div>
          </div>

          <div>
            <div className="section-header">
              <div>
                <h2>{player.currentTrack.title}</h2>
                <div className="track-sub" style={{ fontSize: 15 }}>
                  {player.currentTrack.artist}
                  {player.currentTrack.album ? ` · ${player.currentTrack.album}` : ""}
                </div>
              </div>
              <button className="icon-btn" onClick={() => setExpanded(false)}>
                <X size={24} />
              </button>
            </div>

            <div className="controls-row" style={{ marginBottom: 20 }}>
              <button className="btn" onClick={() => handleToggleLike(player.currentTrack!)}>
                <Heart
                  size={16}
                  fill={likedIds.has(player.currentTrack.id) ? "currentColor" : "none"}
                />
                {likedIds.has(player.currentTrack.id) ? "Liked" : "Like"}
              </button>
              <button className="btn" onClick={() => api.enqueueDownload(player.currentTrack!)}>
                <Download size={16} /> Download
              </button>
              <button
                className="btn"
                onClick={() => {
                  handleHideTrack(player.currentTrack!);
                  setExpanded(false);
                }}
              >
                <EyeOff size={16} /> Don&apos;t Recommend
              </button>
            </div>

            <div className="card" style={{ maxHeight: 340, overflowY: "auto" }}>
              <h3>Synced Lyrics {lyrics?.provider ? `(${lyrics.provider})` : ""}</h3>
              {lyrics?.synced ? (
                lyrics.lines.map((l, i) => (
                  <div
                    key={`${l.timeMs}-${i}`}
                    style={{
                      padding: "4px 0",
                      color: i === activeLyricIndex ? "var(--text-primary)" : "var(--text-secondary)",
                      fontWeight: i === activeLyricIndex ? 700 : 400,
                      cursor: "pointer",
                    }}
                    onClick={() => api.seekTo(Math.max(0, (l.timeMs - lyrics.offsetMs) / 1000))}
                  >
                    {l.text || "♪"}
                  </div>
                ))
              ) : (
                <p style={{ color: "var(--text-secondary)", fontSize: 13 }}>
                  {lyrics?.plain || lyricsStatus || "No lyrics available."}
                </p>
              )}
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
