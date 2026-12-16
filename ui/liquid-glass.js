/* Apple Liquid Glass — Vrai shader optique WebGL2 (GLSL) :
   - SDF super-ellipse / pilule Apple avec profil de lentille convexe z(d) = sqrt(1 - (1 - d/e)^2)
   - Réfraction physique (loi de Snell) + dispersion chromatique de Cauchy (R/V/B) sur les biseaux
   - Flou optique circulaire 16 taps (disque de Vogel, zéro artefact de boîte)
   - Réflexion de Fresnel (Schlick) + caustique interne + reflet spéculaire réactif au curseur
   - 0 % CPU/GPU au repos : ne rend une frame GPU que sur évènement (fond, taille, réglages, survol actif). */
"use strict";

(function () {
  const VS = `#version 300 es
precision highp float;
const vec2 P[3] = vec2[3](vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0));
out vec2 vUv;
void main() {
  vec2 p = P[gl_VertexID];
  vUv = p * 0.5 + 0.5;
  gl_Position = vec4(p, 0.0, 1.0);
}`;

  const FS = `#version 300 es
precision highp float;

in vec2 vUv;
out vec4 fragColor;

uniform sampler2D uWall;
uniform vec2 uSize;        // taille CSS de la barre (w, h)
uniform vec4 uWallMap;     // (barLeft, distFromBottom, monitorW, wallH)
uniform float uRadius;     // rayon arrondi CSS
uniform float uRefract;    // 0..1 intensité réfraction
uniform float uBlur;       // rayon flou optique en px
uniform float uTint;       // 0..1 opacité teinte
uniform float uRim;        // 0..1 intensité reflets bord
uniform int uStyle;        // 0=liquid, 1=light, 2=frost, 3=dark
uniform vec2 uMouse;       // position curseur normalisée dans la barre (0..1)
uniform float uHover;      // 0..1 intensité du reflet spéculaire au survol

// SDF boîte arrondie continue (proche squircle Apple grâce au raccord doux)
float sdRoundedBox(vec2 p, vec2 b, float r) {
  vec2 q = abs(p) - b + vec2(r);
  float ext = length(max(q, 0.0));
  float intr = min(max(q.x, q.y), 0.0);
  return ext + intr - r;
}

vec2 barPxToWallUv(vec2 px) {
  float monX = uWallMap.x + px.x;
  float distBottom = uWallMap.y + (uSize.y - px.y);
  float u = clamp(monX / max(1.0, uWallMap.z), 0.001, 0.999);
  // texture uploadée top-down (UNPACK_FLIP_Y_WEBGL = false) : v=1 est le bas du moniteur
  float v = clamp(1.0 - distBottom / max(1.0, uWallMap.w), 0.001, 0.999);
  return vec2(u, v);
}

// Flou optique circulaire 24 taps (disque de Vogel — angle d'or 2.3999632 rad, zéro grain sur les grands flous)
vec3 sampleBlurred(vec2 px, float radiusPx) {
  if (radiusPx < 0.35) {
    return texture(uWall, barPxToWallUv(px)).rgb;
  }
  vec3 acc = vec3(0.0);
  float wsum = 0.0;
  const float GA = 2.39996323;
  for (int i = 0; i < 24; i++) {
    float fi = float(i);
    float r = sqrt((fi + 0.5) / 24.0);
    float a = fi * GA;
    vec2 off = vec2(cos(a), sin(a)) * (r * radiusPx);
    float w = 1.0 - 0.48 * r * r; // noyau gaussien doux
    acc += texture(uWall, barPxToWallUv(px + off)).rgb * w;
    wsum += w;
  }
  return acc / wsum;
}

// Vibrance Apple (préserve les tons neutres tout en ravivant la couleur sous le verre)
vec3 applyVibrance(vec3 c, float sat, float bright) {
  float luma = dot(c, vec3(0.2126, 0.7152, 0.0722));
  vec3 outC = mix(vec3(luma), c, sat);
  return clamp(outC * bright, 0.0, 1.0);
}

void main() {
  // px : (0,0) en haut à gauche de la barre, (uSize.x, uSize.y) en bas à droite
  vec2 px = vec2(vUv.x * uSize.x, (1.0 - vUv.y) * uSize.y);
  vec2 halfSize = uSize * 0.5;
  vec2 p = px - halfSize;
  float r = min(max(uRadius, 1.0), min(halfSize.x, halfSize.y));

  float d = sdRoundedBox(p, halfSize, r);
  if (d > 1.0) {
    fragColor = vec4(0.0);
    return;
  }
  float alphaMask = smoothstep(0.75, -0.75, d);
  float distEdge = max(0.0, -d);

  // Gradient analytique précis de la SDF (normale 2D sortante)
  vec2 eps = vec2(1.0, 0.0);
  vec2 grad = vec2(
    sdRoundedBox(p + eps.xy, halfSize, r) - sdRoundedBox(p - eps.xy, halfSize, r),
    sdRoundedBox(p + eps.yx, halfSize, r) - sdRoundedBox(p - eps.yx, halfSize, r)
  );
  float gl = length(grad);
  vec2 outDir = gl > 1e-4 ? (grad / gl) : vec2(0.0, -1.0);

  // Profil de lentille convexe Apple Liquid Glass sur le biseau (bevel)
  float bevel = clamp(min(uSize.y * 0.46, 22.0), 8.0, 22.0);
  float t = clamp(distEdge / bevel, 0.0, 1.0);
  // Courbe de dôme convexe adoucie : pente forte près du bord, plate au centre
  float edgeCurve = 1.0 - t;
  float domeSlope = (edgeCurve * edgeCurve * (1.85 - 0.85 * edgeCurve)) / sqrt(max(0.08, 1.0 - 0.82 * edgeCurve * edgeCurve));

  bool useLens = (uStyle == 0 || uStyle == 1) && uRefract > 0.005;
  vec3 N = normalize(vec3(outDir * (useLens ? domeSlope * 1.15 : domeSlope * 0.45), 1.0));
  vec3 V = vec3(0.0, 0.0, -1.0);

  // Réfraction physique de Snell + dispersion chromatique de Cauchy (R/V/B)
  float blurPx = uBlur;
  if (uStyle == 1) blurPx += 9.0;
  else if (uStyle == 2) blurPx += 16.0;
  else if (uStyle == 3) blurPx += 20.0;

  vec3 glassRgb;
  if (useLens && t < 0.995) {
    float thick = (uStyle == 0 ? 34.0 : 24.0) * uRefract;
    vec3 rr = refract(V, N, 1.0 / 1.44);
    vec3 rg = refract(V, N, 1.0 / 1.50);
    vec3 rb = refract(V, N, 1.0 / 1.57);
    vec2 offR = (rr.xy / max(0.25, -rr.z)) * thick;
    vec2 offG = (rg.xy / max(0.25, -rg.z)) * thick;
    vec2 offB = (rb.xy / max(0.25, -rb.z)) * thick;

    // Légère atténuation du flou dans le biseau pour garder le piqué cristallin d'Apple
    float edgeBlur = mix(blurPx * 0.55, blurPx, smoothstep(0.0, 0.7, t));
    if (edgeBlur < 0.4) {
      glassRgb = vec3(
        texture(uWall, barPxToWallUv(px + offR)).r,
        texture(uWall, barPxToWallUv(px + offG)).g,
        texture(uWall, barPxToWallUv(px + offB)).b
      );
    } else {
      // Dispersion chromatique avec flou optique
      vec3 cG = sampleBlurred(px + offG, edgeBlur);
      float rCh = sampleBlurred(px + offR, edgeBlur * 0.85).r;
      float bCh = sampleBlurred(px + offB, edgeBlur * 0.85).b;
      glassRgb = vec3(rCh, cG.g, bCh);
    }
  } else {
    glassRgb = sampleBlurred(px, blurPx);
  }

  // Traitement optique par matériau + contraste adaptatif (lisibilité garantie sur fond clair comme foncé)
  float rawLuma = dot(glassRgb, vec3(0.2126, 0.7152, 0.0722));
  if (uStyle == 0) {
    // Liquid Glass Apple (cristal vibrant + voile adaptatif sur fonds très lumineux pour garder le texte blanc net)
    glassRgb = applyVibrance(glassRgb, 1.66, 1.04);
    float adaptScrim = smoothstep(0.42, 0.90, rawLuma) * 0.34;
    glassRgb = mix(glassRgb, vec3(0.06, 0.07, 0.10), adaptScrim);
    float vFrac = px.y / max(1.0, uSize.y);
    // Absorption douce du verre : léger voile neutre teinté plutôt qu'un lavage blanc qui efface le texte
    vec3 glassTone = mix(vec3(0.88, 0.92, 0.98), vec3(0.10, 0.11, 0.15), clamp(0.45 + smoothstep(0.38, 0.85, rawLuma) * 0.48, 0.0, 0.92));
    float tintAmt = mix(uTint * 0.95, uTint * 0.55, vFrac);
    glassRgb = mix(glassRgb, glassTone, clamp(tintAmt, 0.0, 0.72));
  } else if (uStyle == 1) {
    // Light Liquid Glass (Tahoe clair : plancher lumineux adaptatif pour que le texte sombre reste net même sur fond noir)
    glassRgb = applyVibrance(glassRgb, 1.45, 1.05);
    float darkFloor = smoothstep(0.55, 0.08, rawLuma) * 0.24;
    float lightMix = clamp(0.48 + darkFloor + uTint * 0.46, 0.48, 0.92);
    glassRgb = mix(glassRgb, vec3(0.975, 0.98, 0.995), lightMix);
  } else if (uStyle == 2) {
    // Frosted Glass (satin dépoli homogène, sans bande blanche en haut, lisibilité maximale)
    glassRgb = applyVibrance(glassRgb, 1.58, 0.98);
    float adaptScrim = smoothstep(0.40, 0.88, rawLuma) * 0.32;
    vec3 frostBase = mix(vec3(0.14, 0.15, 0.19), vec3(0.09, 0.10, 0.13), px.y / max(1.0, uSize.y));
    glassRgb = mix(glassRgb, frostBase, clamp(0.26 + adaptScrim + uTint * 0.52, 0.24, 0.86));
  } else {
    // Dark Obsidian Glass (verre fumé profond, reflets fins)
    glassRgb = applyVibrance(glassRgb, 1.32, 0.90);
    glassRgb = mix(glassRgb, vec3(0.05, 0.055, 0.072), clamp(0.58 + uTint * 0.40, 0.56, 0.94));
  }

  // Fresnel physique (Schlick) + caustique directionnelle (lumière rasante en haut à gauche + rebond en bas)
  float ndotv = clamp(N.z, 0.0, 1.0);
  float fresnel = 0.04 + 0.96 * pow(1.0 - ndotv, 4.2);

  vec3 L1 = normalize(vec3(-0.38, -0.82, 0.42)); // lumière zénithale douce (haut-gauche)
  vec3 L2 = normalize(vec3(0.45, 0.78, 0.42));   // caustique interne de retour (bas-droite)
  vec3 H1 = normalize(L1 + vec3(0.0, 0.0, 1.0));
  vec3 H2 = normalize(L2 + vec3(0.0, 0.0, 1.0));
  float spec1 = pow(max(dot(N, H1), 0.0), 28.0);
  float spec2 = pow(max(dot(N, H2), 0.0), 20.0);

  // Fil spéculaire fin sur l'arête (1.5 px du bord)
  float edgeLine = smoothstep(2.4, 0.2, distEdge);
  float topBias = smoothstep(0.65, -0.75, outDir.y);
  float botBias = smoothstep(-0.35, 0.9, outDir.y);

  // Reflet spéculaire dynamique qui glisse avec la souris sur le biseau
  float hoverSpec = 0.0;
  if (uHover > 0.005) {
    vec2 mPx = uMouse * uSize;
    float md = length((px - mPx) * vec2(0.55, 1.25));
    float mFalloff = exp(-md * md / (95.0 * 95.0));
    hoverSpec = mFalloff * (0.22 + 0.55 * fresnel + 0.40 * edgeLine) * uHover;
  }

  float rimScale = uRim * (uStyle == 1 ? 0.85 : 1.0);
  vec3 specular = vec3(1.0) * (
    fresnel * (0.28 * topBias + 0.12 * botBias + 0.06) +
    spec1 * 0.42 +
    spec2 * 0.16 +
    edgeLine * (0.48 * topBias + 0.18 * botBias) +
    hoverSpec
  ) * rimScale;

  // Légère dispersion chaude/froide dans la caustique du biseau en mode Liquid
  if (useLens) {
    float prismGlow = fresnel * edgeLine * uRefract * rimScale * 0.18;
    specular += vec3(0.18, 0.45, 1.0) * prismGlow * topBias;
    specular += vec3(1.0, 0.65, 0.35) * prismGlow * botBias;
  }

  glassRgb = clamp(glassRgb + specular, 0.0, 1.0);
  fragColor = vec4(glassRgb, alphaMask);
}`;

  function createShader(gl, type, src) {
    const sh = gl.createShader(type);
    gl.shaderSource(sh, src);
    gl.compileShader(sh);
    if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) {
      gl.deleteShader(sh);
      return null;
    }
    return sh;
  }

  class LiquidGlassRenderer {
    constructor() {
      this.cv = document.createElement("canvas");
      this.cv.className = "gw-gl";
      this.gl = null;
      this.prog = null;
      this.tex = null;
      this.u = null;
      this.hasTex = false;
      this.texKey = "";
      this.lastDrawSig = "";
      this.mouseX = 0.5;
      this.mouseY = 0.5;
      this.hoverCur = 0;
      this.hoverTgt = 0;
      this.rafId = 0;
      this.lastParams = null;
      this.failed = false;
      this._init();
    }

    _init() {
      try {
        const gl = this.cv.getContext("webgl2", {
          alpha: true,
          premultipliedAlpha: true,
          antialias: false,
          depth: false,
          stencil: false,
          preserveDrawingBuffer: true,
          powerPreference: "low-power",
        });
        if (!gl) { this.failed = true; return; }
        const vs = createShader(gl, gl.VERTEX_SHADER, VS);
        const fs = createShader(gl, gl.FRAGMENT_SHADER, FS);
        if (!vs || !fs) { this.failed = true; return; }
        const prog = gl.createProgram();
        gl.attachShader(prog, vs);
        gl.attachShader(prog, fs);
        gl.linkProgram(prog);
        gl.deleteShader(vs);
        gl.deleteShader(fs);
        if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
          gl.deleteProgram(prog);
          this.failed = true;
          return;
        }
        this.gl = gl;
        this.prog = prog;
        this.tex = gl.createTexture();
        gl.bindTexture(gl.TEXTURE_2D, this.tex);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);

        this.u = {
          wall: gl.getUniformLocation(prog, "uWall"),
          size: gl.getUniformLocation(prog, "uSize"),
          wallMap: gl.getUniformLocation(prog, "uWallMap"),
          radius: gl.getUniformLocation(prog, "uRadius"),
          refract: gl.getUniformLocation(prog, "uRefract"),
          blur: gl.getUniformLocation(prog, "uBlur"),
          tint: gl.getUniformLocation(prog, "uTint"),
          rim: gl.getUniformLocation(prog, "uRim"),
          style: gl.getUniformLocation(prog, "uStyle"),
          mouse: gl.getUniformLocation(prog, "uMouse"),
          hover: gl.getUniformLocation(prog, "uHover"),
        };

        this.cv.addEventListener("webglcontextlost", (e) => {
          e.preventDefault();
          this.hasTex = false;
          this.texKey = "";
          this.lastDrawSig = "";
        });
        this.cv.addEventListener("webglcontextrestored", () => {
          this._init();
          if (this.lastParams) this.render(this.lastParams, true);
        });
      } catch {
        this.failed = true;
      }
    }

    uploadWall(img, key) {
      if (this.failed || !this.gl) return false;
      if (this.hasTex && this.texKey === key) return true;
      const gl = this.gl;
      gl.bindTexture(gl.TEXTURE_2D, this.tex);
      gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, 0);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGB, gl.RGB, gl.UNSIGNED_BYTE, img);
      this.hasTex = true;
      this.texKey = key;
      this.lastDrawSig = "";
      return true;
    }

    setHover(nx, ny, active) {
      if (this.failed || !this.hasTex || !this.lastParams) return;
      const changed = Math.abs(nx - this.mouseX) > 0.008 || Math.abs(ny - this.mouseY) > 0.015 || (active ? 1 : 0) !== this.hoverTgt;
      this.mouseX = Math.max(0, Math.min(1, nx));
      this.mouseY = Math.max(0, Math.min(1, ny));
      this.hoverTgt = active ? 1 : 0;
      if (!changed && Math.abs(this.hoverCur - this.hoverTgt) < 0.015) return;
      if (!this.rafId) {
        this.rafId = setTimeout(() => this._hoverStep(), 33); // 30 FPS max pendant le survol, 0 FPS au repos
      }
    }

    _hoverStep() {
      this.rafId = 0;
      const diff = this.hoverTgt - this.hoverCur;
      if (Math.abs(diff) < 0.02) this.hoverCur = this.hoverTgt;
      else this.hoverCur += diff * 0.34;
      if (this.lastParams) this.render(this.lastParams, true);
      if (Math.abs(this.hoverTgt - this.hoverCur) >= 0.02) {
        this.rafId = setTimeout(() => this._hoverStep(), 33);
      }
    }

    render(params, force) {
      if (this.failed || !this.gl || !this.hasTex) return false;
      this.lastParams = params;
      const { glassEl, w, h, rad, left, distBottom, monW, wallH, p } = params;
      if (w <= 0 || h <= 0) return false;

      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      const pw = Math.max(1, Math.round(w * dpr));
      const ph = Math.max(1, Math.round(h * dpr));

      const sig = `${this.texKey}|${pw}x${ph}|${left.toFixed(1)},${distBottom.toFixed(1)}|${monW}x${wallH}|${p.style}|${p.blur}|${p.refraction}|${p.tint}|${p.rim}|${rad.toFixed(1)}|${this.hoverCur.toFixed(2)}|${this.mouseX.toFixed(3)},${this.mouseY.toFixed(3)}`;
      if (!force && sig === this.lastDrawSig) return true;
      this.lastDrawSig = sig;

      if (this.cv.parentNode !== glassEl) glassEl.insertBefore(this.cv, glassEl.firstChild);
      if (this.cv.width !== pw) this.cv.width = pw;
      if (this.cv.height !== ph) this.cv.height = ph;
      this.cv.style.width = w + "px";
      this.cv.style.height = h + "px";

      const gl = this.gl;
      gl.viewport(0, 0, pw, ph);
      gl.clearColor(0, 0, 0, 0);
      gl.clear(gl.COLOR_BUFFER_BIT);
      gl.useProgram(this.prog);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, this.tex);
      gl.uniform1i(this.u.wall, 0);
      gl.uniform2f(this.u.size, w, h);
      gl.uniform4f(this.u.wallMap, left, distBottom, monW, wallH);
      gl.uniform1f(this.u.radius, rad);
      gl.uniform1f(this.u.refract, Math.max(0, Math.min(100, +p.refraction || 0)) / 100);
      gl.uniform1f(this.u.blur, Math.max(0, Math.min(40, +p.blur || 0)));
      gl.uniform1f(this.u.tint, Math.max(0, Math.min(100, +p.tint || 0)) / 100);
      const rimVal = p.rim == null || p.rim === "" ? 70 : +p.rim;
      gl.uniform1f(this.u.rim, Math.max(0, Math.min(100, rimVal)) / 100);
      const styleId = p.style === "liquid" ? 0 : p.style === "light" ? 1 : p.style === "frost" ? 2 : 3;
      gl.uniform1i(this.u.style, styleId);
      gl.uniform2f(this.u.mouse, this.mouseX, this.mouseY);
      gl.uniform1f(this.u.hover, this.hoverCur);

      gl.drawArrays(gl.TRIANGLES, 0, 3);
      glassEl.classList.add("baked", "gl-ready");
      return true;
    }

    clear(glassEl) {
      if (this.rafId) { clearTimeout(this.rafId); this.rafId = 0; }
      this.lastDrawSig = "";
      this.lastParams = null;
      glassEl.classList.remove("baked", "gl-ready");
    }
  }

  window.LiquidGlassRenderer = LiquidGlassRenderer;
})();
