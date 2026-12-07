import { useEffect, useMemo, useRef, useState } from "react";
import {
  Heart,
  Mic2,
  Pause,
  Play,
  Repeat,
  Repeat1,
  Shuffle,
  SkipBack,
  SkipForward,
  SlidersHorizontal,
  X,
} from "lucide-react";
import { api, formatTime } from "./api";
import { ShaderCanvas, type ShaderUniformState } from "./ShaderCanvas";
import type { LyricsData, ModulePlayerBundle, PlayerState, Track } from "./types";

interface ModulePlayerViewProps {
  bundle: ModulePlayerBundle;
  player: PlayerState;
  lyrics: LyricsData | null;
  activeLyricIndex: number;
  liked: boolean;
  onClose: () => void;
  onTogglePlayPause: () => void;
  onNext: () => void;
  onPrev: () => void;
  onSeek: (secs: number) => void;
  onToggleLike: () => void;
  onToggleShuffle: () => void;
  onCycleRepeat: () => void;
}

interface SettingDef {
  key: string;
  label?: string;
  type?: string;
  default?: string | number | boolean;
  min?: number;
  max?: number;
  step?: number;
  options?: Array<{ value: string; label?: string }>;
}

function argbToCss(raw?: string): string {
  if (!raw) return "transparent";
  if (raw === "accent") return "var(--accent)";
  if (raw === "cover") return "var(--bg-primary)";
  const hex = raw.trim();
  if (/^#[0-9a-fA-F]{8}$/.test(hex)) {
    const a = parseInt(hex.slice(1, 3), 16) / 255;
    const r = parseInt(hex.slice(3, 5), 16);
    const g = parseInt(hex.slice(5, 7), 16);
    const b = parseInt(hex.slice(7, 9), 16);
    return `rgba(${r}, ${g}, ${b}, ${a.toFixed(3)})`;
  }
  return hex;
}

function cssHexToRgba(hex: string): [number, number, number, number] {
  const clean = hex.trim().replace(/^#/, "");
  if (clean.length === 6) {
    return [
      parseInt(clean.slice(0, 2), 16) / 255,
      parseInt(clean.slice(2, 4), 16) / 255,
      parseInt(clean.slice(4, 6), 16) / 255,
      1,
    ];
  }
  return [0.8, 0.65, 0.97, 1];
}

function evalWhen(whenExpr: unknown, settings: Record<string, string>): boolean {
  if (!whenExpr || typeof whenExpr !== "string") return true;
  const parts = whenExpr
    .split(/&&|,/)
    .map((p) => p.trim())
    .filter(Boolean);
  for (const part of parts) {
    if (part.includes("!=")) {
      const [k, v] = part.split("!=").map((s) => s.trim());
      if ((settings[k] ?? "") === v) return false;
    } else if (part.includes("=")) {
      const [k, v] = part.split("=").map((s) => s.trim());
      const cur = settings[k] ?? "";
      if (cur !== v && Number(cur) !== Number(v)) return false;
    } else if (part.startsWith("!")) {
      const k = part.slice(1).trim();
      const cur = (settings[k] ?? "false").toLowerCase();
      if (cur === "true" || cur === "1") return false;
    } else {
      const cur = (settings[part] ?? "false").toLowerCase();
      if (cur !== "true" && cur !== "1") return false;
    }
  }
  return true;
}

function formatTemplate(tpl: string, track: Track, player: PlayerState): string {
  return tpl
    .replace(/\{title\}/g, track.title || "")
    .replace(/\{artist\}/g, track.artist || "")
    .replace(/\{album\}/g, track.album || "")
    .replace(/\{position\}/g, formatTime(player.positionSecs))
    .replace(/\{duration\}/g, formatTime(player.durationSecs))
    .replace(/\{codec\}/g, track.source === "monochrome" ? "FLAC" : "OPUS")
    .replace(/\{kbps\}/g, track.source === "monochrome" ? "960" : "160")
    .replace(/\{khz\}/g, "48");
}

export function ModulePlayerView({
  bundle,
  player,
  lyrics,
  activeLyricIndex,
  liked,
  onClose,
  onTogglePlayPause,
  onNext,
  onPrev,
  onSeek,
  onToggleLike,
  onToggleShuffle,
  onCycleRepeat,
}: ModulePlayerViewProps) {
  const track = player.currentTrack;
  const settingDefs: SettingDef[] = Array.isArray(bundle.settings)
    ? (bundle.settings as SettingDef[])
    : [];

  const [modSettings, setModSettings] = useState<Record<string, string>>(() => {
    const init: Record<string, string> = {};
    for (const s of settingDefs) {
      if (s.key) init[s.key] = s.default !== undefined ? String(s.default) : "";
    }
    return init;
  });

  const [showCustomise, setShowCustomise] = useState(false);
  const [stageScale, setStageScale] = useState(1);

  // Keep stage cleanly scaled to fit the Linux window
  useEffect(() => {
    const updateScale = () => {
      const baseH = 920;
      const baseW = 540;
      const s = Math.min(
        (window.innerHeight - 32) / baseH,
        (window.innerWidth - 32) / baseW,
        1.15,
      );
      setStageScale(Math.max(0.45, s));
    };
    updateScale();
    window.addEventListener("resize", updateScale);
    return () => window.removeEventListener("resize", updateScale);
  }, []);

  // Live uniform ref updated every render without re-mounting WebGL canvases
  const accentHex =
    getComputedStyle(document.documentElement).getPropertyValue("--accent").trim() || "#cba6f7";
  const accentRgba = useMemo(() => cssHexToRgba(accentHex), [accentHex]);
  const coverRgba = useMemo<[number, number, number, number]>(
    () => [accentRgba[0], accentRgba[1], accentRgba[2], 1],
    [accentRgba],
  );

  const progress =
    player.durationSecs > 0
      ? Math.min(1, Math.max(0, player.positionSecs / player.durationSecs))
      : 0;

  const uniformStateRef = useRef<ShaderUniformState>({
    playing: player.isPlaying,
    progress,
    coverRgba,
    accentRgba,
  });
  uniformStateRef.current = {
    playing: player.isPlaying,
    progress,
    coverRgba,
    accentRgba,
  };

  if (!track) return null;

  const playerSpec = (bundle.player || {}) as Record<string, unknown>;
  const rootBlocks = Array.isArray(playerSpec.blocks)
    ? (playerSpec.blocks as Array<Record<string, unknown>>)
    : [];
  const dimAmount = typeof playerSpec.dim === "number" ? playerSpec.dim : 0.5;
  const spinSpeed = modSettings.coverSpin && modSettings.coverSpin !== "false" ? modSettings.coverSpin : null;

  const resolveModuleAsset = (rel?: string) => {
    if (!rel) return null;
    if (rel.startsWith("http://") || rel.startsWith("https://")) return rel;
    return api.toAssetUrl(`${bundle.moduleDir}/${rel}`);
  };

  const renderBlock = (block: Record<string, unknown>, keyPath: string): React.ReactNode => {
    if (!evalWhen(block.when, modSettings)) return null;

    const type = String(block.type || "");
    const x = typeof block.x === "number" ? block.x : 0;
    const y = typeof block.y === "number" ? block.y : 0;
    const w = typeof block.width === "number" ? block.width : undefined;
    const h = typeof block.height === "number" ? block.height : undefined;
    const corner = typeof block.corner === "number" ? block.corner : undefined;
    const children = Array.isArray(block.blocks)
      ? (block.blocks as Array<Record<string, unknown>>)
      : [];

    const hasPos = typeof block.x === "number" || typeof block.y === "number";
    const posStyle: React.CSSProperties = hasPos
      ? {
          position: "absolute",
          left: "50%",
          top: "50%",
          transform: `translate(calc(-50% + ${x}px), calc(-50% + ${y}px))`,
          width: w,
          height: h,
        }
      : {
          position: "relative",
          width: w,
          height: h,
        };

    if (type === "shader") {
      const shaderPath = String(block.shader || "");
      const agsl = bundle.shaders[shaderPath];
      if (!agsl) return null;
      const uniforms: Record<string, number> = {};
      if (block.uniforms && typeof block.uniforms === "object") {
        for (const [uk, uv] of Object.entries(block.uniforms as Record<string, unknown>)) {
          if (typeof uv === "number") uniforms[uk] = uv;
          else if (typeof uv === "string" && !Number.isNaN(Number(uv))) uniforms[uk] = Number(uv);
        }
      }
      const isBackdrop =
        shaderPath.includes("space") ||
        shaderPath.includes("sky_") ||
        shaderPath.includes("meteor") ||
        shaderPath.includes("dim");
      return (
        <ShaderCanvas
          key={keyPath}
          agslSource={agsl}
          stateRef={uniformStateRef}
          extraUniforms={uniforms}
          fallbackColor={typeof block.fallback === "string" ? argbToCss(block.fallback) : undefined}
          style={
            isBackdrop && !w && !h
              ? {
                  position: "fixed",
                  inset: 0,
                  width: "100vw",
                  height: "100vh",
                  zIndex: 0,
                }
              : {
                  ...posStyle,
                  width: w ?? "100%",
                  height: h ?? "100%",
                  borderRadius: corner,
                }
          }
        />
      );
    }

    if (type === "stack" || type === "box") {
      return (
        <div
          key={keyPath}
          style={{
            ...posStyle,
            width: w ?? "100%",
            height: h ?? "100%",
            borderRadius: corner,
            background: typeof block.color === "string" ? argbToCss(block.color) : undefined,
            pointerEvents: "none",
          }}
        >
          {children.map((c, i) => renderBlock(c, `${keyPath}.${i}`))}
        </div>
      );
    }

    if (type === "cover") {
      const size = typeof block.size === "number" ? block.size : w || 220;
      const radius =
        block.shape === "circle" || corner === 999 || (corner && corner >= size / 2)
          ? "999px"
          : `${corner ?? 24}px`;
      const coverSrc = track.customCover1x1
        ? api.toAssetUrl(track.customCover1x1)
        : track.thumbnailUrl || "";
      return (
        <div
          key={keyPath}
          style={{
            ...posStyle,
            width: size,
            height: size,
            borderRadius: radius,
            overflow: "hidden",
            boxShadow: "0 18px 48px rgba(0, 0, 0, 0.55)",
            pointerEvents: "auto",
          }}
        >
          {coverSrc && (
            <img
              src={coverSrc}
              alt={track.title}
              className={spinSpeed && player.isPlaying ? "orbit-spin" : undefined}
              style={{ width: "100%", height: "100%", objectFit: "cover" }}
            />
          )}
        </div>
      );
    }

    if (type === "title") {
      return (
        <div
          key={keyPath}
          style={{
            ...posStyle,
            fontSize: typeof block.size === "number" ? block.size : 24,
            fontWeight: 700,
            color: typeof block.color === "string" ? argbToCss(block.color) : "#ffffff",
            textAlign: "center",
            whiteSpace: "nowrap",
            overflow: "hidden",
            textOverflow: "ellipsis",
            maxWidth: w ?? 420,
            textShadow: "0 2px 14px rgba(0,0,0,0.65)",
          }}
        >
          {track.title}
        </div>
      );
    }

    if (type === "artist") {
      return (
        <div
          key={keyPath}
          style={{
            ...posStyle,
            fontSize: typeof block.size === "number" ? block.size : 15,
            fontWeight: 500,
            color: typeof block.color === "string" ? argbToCss(block.color) : "rgba(255,255,255,0.75)",
            textAlign: "center",
            whiteSpace: "nowrap",
            overflow: "hidden",
            textOverflow: "ellipsis",
            maxWidth: w ?? 380,
          }}
        >
          {track.artist}
        </div>
      );
    }

    if (type === "text") {
      const raw = String(block.text || "");
      return (
        <div
          key={keyPath}
          style={{
            ...posStyle,
            fontSize: typeof block.size === "number" ? block.size : 12,
            color: typeof block.color === "string" ? argbToCss(block.color) : "rgba(255,255,255,0.75)",
            textAlign: "center",
            letterSpacing: "0.05em",
          }}
        >
          {formatTemplate(raw, track, player)}
        </div>
      );
    }

    if (type === "time") {
      const isRemaining = block.kind === "remaining" || block.role === "duration";
      const val = isRemaining
        ? formatTime(player.durationSecs)
        : formatTime(player.positionSecs);
      return (
        <div
          key={keyPath}
          style={{
            ...posStyle,
            fontSize: typeof block.size === "number" ? block.size : 12,
            color: "rgba(255,255,255,0.72)",
            fontVariantNumeric: "tabular-nums",
          }}
        >
          {val}
        </div>
      );
    }

    if (type === "progress") {
      return (
        <div
          key={keyPath}
          style={{
            ...posStyle,
            width: w ?? 325,
            height: h ?? 32,
            display: "flex",
            alignItems: "center",
            pointerEvents: "auto",
            cursor: "pointer",
          }}
          onClick={(e) => {
            const rect = e.currentTarget.getBoundingClientRect();
            const frac = Math.min(1, Math.max(0, (e.clientX - rect.left) / rect.width));
            onSeek(frac * Math.max(1, player.durationSecs));
          }}
        >
          <input
            type="range"
            min={0}
            max={Math.max(1, player.durationSecs)}
            step={0.5}
            value={Math.min(player.positionSecs, Math.max(1, player.durationSecs))}
            onChange={(e) => onSeek(Number(e.target.value))}
            style={{ width: "100%", opacity: 0.02, height: "100%", cursor: "pointer" }}
            aria-label="Seek"
          />
        </div>
      );
    }

    if (type === "lyrics") {
      const activeLine =
        lyrics?.synced && activeLyricIndex >= 0
          ? lyrics.lines[activeLyricIndex]?.text
          : lyrics?.plain?.split("\n")[0];
      if (!activeLine) return null;
      return (
        <div
          key={keyPath}
          style={{
            ...posStyle,
            maxWidth: w ?? 380,
            textAlign: "center",
            fontSize: typeof block.size === "number" ? block.size : 15,
            fontWeight: 600,
            color: "#ffffff",
            textShadow: "0 2px 16px rgba(0,0,0,0.8)",
          }}
        >
          {activeLine}
        </div>
      );
    }

    if (type === "button") {
      const action = String(block.action || block.id || "").toLowerCase();
      const iconPath =
        action.includes("play") && player.isPlaying && typeof block.activeIcon === "string"
          ? block.activeIcon
          : typeof block.icon === "string"
            ? block.icon
            : undefined;
      const iconUrl = resolveModuleAsset(iconPath);
      const btnSize = typeof block.size === "number" ? block.size : w || 44;

      const handleClick = () => {
        if (action.includes("play") || action.includes("pause")) onTogglePlayPause();
        else if (action.includes("next")) onNext();
        else if (action.includes("prev")) onPrev();
        else if (action.includes("like") || action.includes("heart")) onToggleLike();
        else if (action.includes("shuffle")) onToggleShuffle();
        else if (action.includes("repeat")) onCycleRepeat();
        else if (action.includes("menu") || action.includes("custom") || action.includes("edit"))
          setShowCustomise((v) => !v);
      };

      const renderFallbackIcon = () => {
        if (action.includes("play") || action.includes("pause"))
          return player.isPlaying ? <Pause size={22} /> : <Play size={22} />;
        if (action.includes("next")) return <SkipForward size={20} />;
        if (action.includes("prev")) return <SkipBack size={20} />;
        if (action.includes("like") || action.includes("heart"))
          return <Heart size={19} fill={liked ? "currentColor" : "none"} />;
        if (action.includes("shuffle")) return <Shuffle size={18} />;
        if (action.includes("repeat"))
          return player.repeatMode === "one" ? <Repeat1 size={18} /> : <Repeat size={18} />;
        if (action.includes("lyric")) return <Mic2 size={18} />;
        return null;
      };

      return (
        <button
          key={keyPath}
          onClick={handleClick}
          title={action || "Action"}
          style={{
            ...posStyle,
            width: btnSize,
            height: btnSize,
            borderRadius: "999px",
            border: "none",
            background: "transparent",
            color: "#ffffff",
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
            cursor: "pointer",
            pointerEvents: "auto",
          }}
        >
          {iconUrl ? (
            <img
              src={iconUrl}
              alt={action}
              style={{ width: Math.min(28, btnSize * 0.62), height: Math.min(28, btnSize * 0.62), objectFit: "contain" }}
            />
          ) : (
            renderFallbackIcon()
          )}
        </button>
      );
    }

    if (type === "space") {
      return <div key={keyPath} style={{ height: typeof block.size === "number" ? block.size : 8 }} />;
    }

    return null;
  };

  return (
    <div
      className="module-player-overlay"
      style={{
        position: "fixed",
        inset: 0,
        zIndex: 35,
        background: "#05060b",
        overflow: "hidden",
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
      }}
    >
      {/* Blurred album cover base layer */}
      {track.thumbnailUrl && (
        <img
          src={track.thumbnailUrl}
          alt=""
          style={{
            position: "fixed",
            inset: 0,
            width: "100%",
            height: "100%",
            objectFit: "cover",
            filter: `blur(42px) brightness(${Math.max(0.15, 1 - dimAmount)}) saturate(1.3)`,
            transform: "scale(1.12)",
            zIndex: 0,
            pointerEvents: "none",
          }}
        />
      )}

      {/* Top overlay controls */}
      <div
        style={{
          position: "fixed",
          top: 16,
          right: 18,
          zIndex: 50,
          display: "flex",
          gap: 10,
        }}
      >
        {settingDefs.length > 0 && (
          <button className="btn" onClick={() => setShowCustomise((v) => !v)}>
            <SlidersHorizontal size={16} /> Customise
          </button>
        )}
        <button className="icon-btn" onClick={onClose} style={{ background: "rgba(0,0,0,0.45)", color: "#fff" }}>
          <X size={22} />
        </button>
      </div>

      {/* Scaled declarative player stage */}
      <div
        style={{
          position: "relative",
          width: 520,
          height: 900,
          transform: `scale(${stageScale})`,
          transformOrigin: "center center",
          zIndex: 10,
        }}
      >
        {rootBlocks.map((b, i) => renderBlock(b, `r.${i}`))}
      </div>

      {/* Live Module Settings Drawer */}
      {showCustomise && (
        <div
          className="card"
          style={{
            position: "fixed",
            top: 66,
            right: 18,
            bottom: 18,
            width: 310,
            zIndex: 60,
            overflowY: "auto",
            background: "rgba(14, 16, 26, 0.9)",
            backdropFilter: "blur(24px)",
          }}
        >
          <h3>Customise Module</h3>
          {settingDefs.map((s) => (
            <div key={s.key} className="setting-row">
              <span style={{ fontSize: 13 }}>{s.label || s.key}</span>
              {s.type === "toggle" ? (
                <input
                  type="checkbox"
                  checked={modSettings[s.key] === "true"}
                  onChange={(e) =>
                    setModSettings((prev) => ({
                      ...prev,
                      [s.key]: e.target.checked ? "true" : "false",
                    }))
                  }
                />
              ) : s.type === "select" && s.options ? (
                <select
                  className="input"
                  style={{ maxWidth: 150, padding: "6px 10px", fontSize: 12 }}
                  value={modSettings[s.key] ?? ""}
                  onChange={(e) =>
                    setModSettings((prev) => ({ ...prev, [s.key]: e.target.value }))
                  }
                >
                  {s.options.map((opt) => (
                    <option key={opt.value} value={opt.value}>
                      {opt.label || opt.value}
                    </option>
                  ))}
                </select>
              ) : (
                <input
                  className="input"
                  type="range"
                  min={s.min ?? 0}
                  max={s.max ?? 100}
                  step={s.step ?? 1}
                  style={{ maxWidth: 120 }}
                  value={Number(modSettings[s.key] ?? 0)}
                  onChange={(e) =>
                    setModSettings((prev) => ({ ...prev, [s.key]: e.target.value }))
                  }
                />
              )}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
