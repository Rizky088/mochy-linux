/**
 * Transpiles Android AGSL (Skia RuntimeShader) fragment shaders into WebGL2 GLSL ES 3.00.
 *
 * Mochy Ext visual player packs (e.g. Yeno's Orbit) ship `.agsl` shaders with:
 * - `float2`/`float3`/`float4`, `half`/`half2`/`half3`/`half4`, `int2`/`int3`/`int4`
 * - `layout(color) uniform half4 cover;`
 * - `half4 main(float2 fragCoord)` entrypoint (top-left origin, premultiplied RGBA)
 */
export function transpileAgslToGlsl300(agsl: string): string {
  let src = agsl.replace(/\r\n/g, "\n");

  // Strip `layout(...)` qualifiers such as `layout(color)`
  src = src.replace(/\blayout\s*\([^)]*\)\s*/g, "");

  // Replace AGSL matrix types first
  const typeReplacements: Array<[RegExp, string]> = [
    [/\b(?:float|half)2x2\b/g, "mat2"],
    [/\b(?:float|half)3x3\b/g, "mat3"],
    [/\b(?:float|half)4x4\b/g, "mat4"],
    [/\b(?:float|half)4\b/g, "vec4"],
    [/\b(?:float|half)3\b/g, "vec3"],
    [/\b(?:float|half)2\b/g, "vec2"],
    [/\bhalf\b/g, "float"],
    [/\bint4\b/g, "ivec4"],
    [/\bint3\b/g, "ivec3"],
    [/\bint2\b/g, "ivec2"],
    [/\bbool4\b/g, "bvec4"],
    [/\bbool3\b/g, "bvec3"],
    [/\bbool2\b/g, "bvec2"],
  ];

  for (const [pattern, replacement] of typeReplacements) {
    src = src.replace(pattern, replacement);
  }

  // Rename AGSL entrypoint `vec4 main(vec2 ...)` -> `vec4 agslMain(vec2 ...)`
  let hasMain = false;
  src = src.replace(/\bvec4\s+main\s*\(\s*vec2\s+([A-Za-z_]\w*)\s*\)/, (_m, argName) => {
    hasMain = true;
    return `vec4 agslMain(vec2 ${argName})`;
  });

  if (!hasMain) {
    // Fallback if shader uses `vec4 main(in vec2 ...)`
    src = src.replace(/\bvec4\s+main\s*\(\s*in\s+vec2\s+([A-Za-z_]\w*)\s*\)/, (_m, argName) => {
      hasMain = true;
      return `vec4 agslMain(vec2 ${argName})`;
    });
  }

  // Provide `saturate` helper if referenced and not already defined
  const needsSaturate =
    /\bsaturate\s*\(/.test(src) && !/\b(?:float|vec[234])\s+saturate\s*\(/.test(src);
  const saturateHelpers = needsSaturate
    ? `
float saturate(float x) { return clamp(x, 0.0, 1.0); }
vec2 saturate(vec2 x) { return clamp(x, 0.0, 1.0); }
vec3 saturate(vec3 x) { return clamp(x, 0.0, 1.0); }
vec4 saturate(vec4 x) { return clamp(x, 0.0, 1.0); }
`
    : "";

  // Ensure `size` uniform exists for Y-axis flip even if a shader didn't declare it
  const hasSizeUniform = /\buniform\s+vec2\s+size\b/.test(src);
  const sizeDecl = hasSizeUniform ? "" : "uniform vec2 size;\n";

  return `#version 300 es
precision highp float;
precision highp int;
${sizeDecl}${saturateHelpers}
out vec4 _mochyFragColor;

${src}

void main() {
  vec2 _fc = vec2(gl_FragCoord.x, max(1.0, size.y) - gl_FragCoord.y);
  _mochyFragColor = agslMain(_fc);
}
`;
}

export const FULLSCREEN_VERTEX_SHADER_300 = `#version 300 es
precision highp float;
const vec2 POS[3] = vec2[3](
  vec2(-1.0, -1.0),
  vec2( 3.0, -1.0),
  vec2(-1.0,  3.0)
);
void main() {
  gl_Position = vec4(POS[gl_VertexID], 0.0, 1.0);
}
`;
