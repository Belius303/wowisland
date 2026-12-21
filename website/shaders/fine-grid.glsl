precision highp float;

/** @resolution */
uniform vec2 u_resolution;

/**
 * @label Ground
 * @color
 * @default #0B1220
 */
uniform vec3 u_ground;

/**
 * @label Lines
 * @color
 * @default #5B8CFF
 */
uniform vec3 u_line;

/**
 * @label Cell
 * @default 32
 * @range 8, 160
 */
uniform float u_cell;

/**
 * @label Major Every
 * @default 4
 * @range 1, 12
 */
uniform float u_major;

/**
 * @label Strength
 * @default 0.35
 * @range 0, 1
 */
uniform float u_strength;

/**
 * @label Dots
 * @default 0
 * @range 0, 1
 */
uniform float u_dots;

/**
 * @label Fade
 * @default 0.6
 * @range 0, 1
 */
uniform float u_fade;

/**
 * @label Focus X
 * @default 0.5
 * @range 0, 1
 */
uniform float u_focusX;

/**
 * @label Focus Y
 * @default 0.4
 * @range 0, 1
 */
uniform float u_focusY;

float gridLine(vec2 p, float cell, float width) {
  vec2 d = abs(fract(p / cell - 0.5) - 0.5) * cell;
  return 1.0 - smoothstep(width - 0.5, width + 0.5, min(d.x, d.y));
}

void main() {
  vec2 uv = gl_FragCoord.xy / u_resolution;
  vec2 p = gl_FragCoord.xy;
  float minor = gridLine(p, u_cell, 0.5);
  float major = gridLine(p, u_cell * u_major, 0.9);
  vec2 d = abs(fract(p / u_cell - 0.5) - 0.5) * u_cell;
  float dots = 1.0 - smoothstep(1.0, 2.0, length(d));
  float lines = mix(max(minor * 0.45, major), dots, step(0.5, u_dots));
  vec2 aspect = vec2(u_resolution.x / u_resolution.y, 1.0);
  float dist = length((uv - vec2(u_focusX, 1.0 - u_focusY)) * aspect);
  float fade = mix(1.0, 1.0 - smoothstep(0.1, 0.9, dist), u_fade);
  gl_FragColor = vec4(mix(u_ground, u_line, lines * u_strength * fade), 1.0);
}
