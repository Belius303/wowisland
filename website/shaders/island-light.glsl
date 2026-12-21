precision highp float;

/** @resolution */
uniform vec2 u_resolution;

/** @time */
uniform float u_time;

/** @mouse */
uniform vec2 u_mouse;

/**
 * @label Ground
 * @color
 * @default #05050F
 */
uniform vec3 u_ground;

/**
 * @label Core light
 * @color
 * @default #FF7A59
 */
uniform vec3 u_core;

/**
 * @label Halo
 * @color
 * @default #FF3D7F
 */
uniform vec3 u_halo;

/**
 * @label Violet
 * @color
 * @default #9B4DFF
 */
uniform vec3 u_violet;

/**
 * @label Blue
 * @color
 * @default #4F7CFF
 */
uniform vec3 u_blue;

/**
 * @label Source depth
 * @default 0.06
 * @range 0, 1
 */
uniform float u_source;

/**
 * @label Spread
 * @default 0.55
 * @range 0.1, 1.5
 */
uniform float u_spread;

/**
 * @label Intensity
 * @default 1.0
 * @range 0, 2
 */
uniform float u_intensity;

/**
 * @label Floor grid
 * @default 0.3
 * @range 0, 1
 */
uniform float u_grid;

/**
 * @label Grain
 * @default 0.05
 * @range 0, 0.3
 */
uniform float u_grain;

float hash(vec2 p) {
  p = fract(p * vec2(123.34, 456.21));
  p += dot(p, p + 45.32);
  return fract(p.x * p.y);
}

float noise(vec2 p) {
  vec2 i = floor(p);
  vec2 f = fract(p);
  vec2 u = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x),
             mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x), u.y);
}

float fbm(vec2 p) {
  float v = 0.0;
  float a = 0.5;
  for (int i = 0; i < 5; i++) {
    v += a * noise(p);
    p = p * 2.03 + vec2(1.7, 9.2);
    a *= 0.5;
  }
  return v;
}

void main() {
  vec2 R = u_resolution;
  vec2 uv = gl_FragCoord.xy / R;
  float aspect = R.x / R.y;
  float t = u_time;

  vec2 src = vec2(0.5, 1.0 - u_source);
  if (u_mouse.x > 0.0 || u_mouse.y > 0.0) {
    src.x += (u_mouse.x / R.x - 0.5) * 0.05;
  }
  vec2 d = uv - src;
  d.x *= aspect;

  float below = max(-d.y, 0.0);
  float width = 0.07 + below * u_spread;
  float cone = exp(-pow(d.x / width, 2.0) * 1.7) * smoothstep(-0.01, 0.10, below) * exp(-below * 1.25);

  float r = length(d * vec2(0.42, 1.0));
  float glow = exp(-r * 7.0);

  float n = fbm(vec2(d.x * 2.4, d.y * 1.5 + t * 0.05) + vec2(fbm(d * 3.1 - t * 0.03), 0.0));
  float vol = cone * (0.45 + 1.05 * n);

  float side = clamp(abs(d.x) / (width * 1.7), 0.0, 1.0);
  vec3 col = mix(u_core, u_halo, smoothstep(0.0, 0.5, side + below * 0.35));
  col = mix(col, u_violet, smoothstep(0.35, 0.85, side + below * 0.3));
  col = mix(col, u_blue, smoothstep(0.75, 1.0, side));

  vec3 c = u_ground;
  c += col * vol * 0.85 * u_intensity;
  c += mix(u_core, u_halo, 0.45) * glow * 0.55 * u_intensity;

  c += u_blue * 0.12 * exp(-length((uv - vec2(0.0, 1.0)) * vec2(1.1, 1.5)) * 2.0);
  c += u_violet * 0.09 * exp(-length((uv - vec2(1.0, 0.7)) * vec2(1.1, 1.6)) * 2.2);

  float horizon = 0.30;
  if (uv.y < horizon) {
    float z = horizon - uv.y;
    float depth = 0.055 / (z + 0.004);
    vec2 g = vec2((uv.x - 0.5) * aspect * depth * 7.0, depth * 2.2 + t * 0.18);
    vec2 gf = abs(fract(g) - 0.5);
    float fw = clamp(0.025 * depth, 0.02, 0.45);
    float lineX = smoothstep(0.5 - fw, 0.5, gf.x);
    float lineY = smoothstep(0.5 - fw, 0.5, gf.y);
    float lines = max(lineX, lineY);
    float fade = smoothstep(0.0, 0.10, z) * smoothstep(horizon + 0.02, 0.06, z * 0.6 + 0.12);
    float center = exp(-pow((uv.x - 0.5) * aspect * 1.1, 2.0));
    vec3 gridCol = mix(u_violet, u_halo, center * 0.6);
    c += gridCol * lines * fade * (0.25 + 0.75 * center) * u_grid * 0.55;
    c += mix(u_halo, u_violet, 0.5) * exp(-z * 26.0) * 0.18 * u_grid * center;
  }

  float vig = smoothstep(1.25, 0.35, length((uv - vec2(0.5, 0.62)) * vec2(aspect * 0.62, 1.0)));
  c *= mix(0.55, 1.0, vig);

  c += (hash(gl_FragCoord.xy + fract(t) * 91.7) - 0.5) * u_grain;

  gl_FragColor = vec4(c, 1.0);
}
