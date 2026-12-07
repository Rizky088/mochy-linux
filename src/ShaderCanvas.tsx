import { useEffect, useRef, useState } from "react";
import { FULLSCREEN_VERTEX_SHADER_300, transpileAgslToGlsl300 } from "./agsl";

export interface ShaderUniformState {
  playing: boolean;
  progress: number;
  coverRgba: [number, number, number, number];
  accentRgba: [number, number, number, number];
  extraUniforms?: Record<string, number>;
}

interface ShaderCanvasProps {
  agslSource: string;
  stateRef: React.MutableRefObject<ShaderUniformState>;
  extraUniforms?: Record<string, number>;
  fallbackColor?: string;
  className?: string;
  style?: React.CSSProperties;
}

function compileShader(gl: WebGL2RenderingContext, type: number, source: string): WebGLShader | null {
  const sh = gl.createShader(type);
  if (!sh) return null;
  gl.shaderSource(sh, source);
  gl.compileShader(sh);
  if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) {
    console.warn("[Mochy AGSL] Shader compile failed:", gl.getShaderInfoLog(sh));
    gl.deleteShader(sh);
    return null;
  }
  return sh;
}

export function ShaderCanvas({
  agslSource,
  stateRef,
  extraUniforms,
  fallbackColor,
  className,
  style,
}: ShaderCanvasProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const extraRef = useRef<Record<string, number> | undefined>(extraUniforms);
  extraRef.current = extraUniforms;
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    setFailed(false);
    const canvas = canvasRef.current;
    if (!canvas) return;

    const gl = canvas.getContext("webgl2", {
      alpha: true,
      antialias: false,
      depth: false,
      stencil: false,
      premultipliedAlpha: true,
      preserveDrawingBuffer: false,
    });
    if (!gl) {
      setFailed(true);
      return;
    }

    const fragSrc = transpileAgslToGlsl300(agslSource);
    const vs = compileShader(gl, gl.VERTEX_SHADER, FULLSCREEN_VERTEX_SHADER_300);
    const fs = compileShader(gl, gl.FRAGMENT_SHADER, fragSrc);
    if (!vs || !fs) {
      if (vs) gl.deleteShader(vs);
      if (fs) gl.deleteShader(fs);
      setFailed(true);
      return;
    }

    const prog = gl.createProgram();
    if (!prog) {
      gl.deleteShader(vs);
      gl.deleteShader(fs);
      setFailed(true);
      return;
    }

    gl.attachShader(prog, vs);
    gl.attachShader(prog, fs);
    gl.linkProgram(prog);
    gl.deleteShader(vs);
    gl.deleteShader(fs);

    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
      console.warn("[Mochy AGSL] Program link failed:", gl.getProgramInfoLog(prog));
      gl.deleteProgram(prog);
      setFailed(true);
      return;
    }

    // Cache all active uniform locations
    const uniformLocs = new Map<string, WebGLUniformLocation>();
    const numUniforms = gl.getProgramParameter(prog, gl.ACTIVE_UNIFORMS) as number;
    for (let i = 0; i < numUniforms; i++) {
      const info = gl.getActiveUniform(prog, i);
      if (!info) continue;
      const loc = gl.getUniformLocation(prog, info.name);
      if (loc) uniformLocs.set(info.name, loc);
    }

    const vao = gl.createVertexArray();
    let rafId = 0;
    const startMs = performance.now();

    const set1f = (name: string, v: number) => {
      const loc = uniformLocs.get(name);
      if (loc) gl.uniform1f(loc, v);
    };

    const render = (now: number) => {
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      const rect = canvas.getBoundingClientRect();
      const targetW = Math.max(1, Math.round(rect.width * dpr));
      const targetH = Math.max(1, Math.round(rect.height * dpr));
      if (canvas.width !== targetW || canvas.height !== targetH) {
        canvas.width = targetW;
        canvas.height = targetH;
      }

      gl.viewport(0, 0, targetW, targetH);
      gl.clearColor(0, 0, 0, 0);
      gl.clear(gl.COLOR_BUFFER_BIT);
      gl.useProgram(prog);

      const t = (now - startMs) / 1000;
      const st = stateRef.current;
      const playingVal = st.playing ? 1.0 : 0.0;

      // Smooth reactive pseudo-audio envelope when playing (mpv doesn't expose raw FFT via JSON IPC)
      const bass = st.playing
        ? 0.35 + 0.32 * Math.pow(0.5 + 0.5 * Math.sin(t * 4.4), 2.0) + 0.14 * Math.sin(t * 9.7)
        : 0.06;
      const mid = st.playing
        ? 0.3 + 0.25 * (0.5 + 0.5 * Math.sin(t * 6.3 + 1.1))
        : 0.05;
      const treble = st.playing
        ? 0.25 + 0.22 * (0.5 + 0.5 * Math.sin(t * 11.2 + 2.3))
        : 0.04;
      const level = (bass + mid + treble) / 3.0;

      const sizeLoc = uniformLocs.get("size");
      if (sizeLoc) gl.uniform2f(sizeLoc, targetW, targetH);

      set1f("density", dpr);
      set1f("time", t);
      set1f("playing", playingVal);
      set1f("progress", st.progress);
      set1f("bass", bass);
      set1f("mid", mid);
      set1f("treble", treble);
      set1f("level", level);

      const coverLoc = uniformLocs.get("cover");
      if (coverLoc) gl.uniform4fv(coverLoc, st.coverRgba);
      const accentLoc = uniformLocs.get("accent");
      if (accentLoc) gl.uniform4fv(accentLoc, st.accentRgba);

      const extras = extraRef.current;
      if (extras) {
        for (const [k, v] of Object.entries(extras)) {
          set1f(k, v);
        }
      }

      gl.bindVertexArray(vao);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      rafId = requestAnimationFrame(render);
    };

    rafId = requestAnimationFrame(render);

    return () => {
      cancelAnimationFrame(rafId);
      if (vao) gl.deleteVertexArray(vao);
      gl.deleteProgram(prog);
    };
  }, [agslSource]);

  if (failed) {
    return (
      <div
        className={className}
        style={{
          ...style,
          background:
            fallbackColor && fallbackColor !== "#00000000" ? fallbackColor : "transparent",
        }}
      />
    );
  }

  return (
    <canvas
      ref={canvasRef}
      className={className}
      style={{
        display: "block",
        pointerEvents: "none",
        ...style,
      }}
    />
  );
}
