// Le décor et le verre qui le plie. Tout est peint directement à l'écran, en un passage : la photo ou le film d'abord, puis
// l'autre monde à travers l'île, puis la plaque de verre, qui ne recopie que le petit bout de mer qu'elle recouvre.
const VS = `#version 300 es
void main(){vec2 p=vec2((gl_VertexID<<1)&2,gl_VertexID&2);gl_Position=vec4(p*2.-1.,0,1);}`;

// uVue : bord gauche, bord bas (px de page) et pixels par px ; la même fonction sert à l'écran et au petit bout sous le verre
const TETE = `#version 300 es
precision highp float;
uniform vec4 uVue;uniform vec2 uRes;uniform float uTime;
out vec4 o;
vec2 ici(){return vec2(uVue.x+gl_FragCoord.x/uVue.z,uVue.y-gl_FragCoord.y/uVue.w);}
float box(vec2 p,vec2 b,float r){vec2 q=abs(p)-b+r;return length(max(q,0.))+min(max(q.x,q.y),0.)-r;}
`;

const FILM = TETE + `
uniform sampler2D uA,uB;uniform float uMix,uHz,uAmp;uniform vec2 uFs;
void main(){
  vec2 p=ici();float s=max(uRes.x/uFs.x,uRes.y/uFs.y);vec2 uv=(p-uRes*.5)/s/uFs+.5;
  float b=uv.y-uHz;
  if(uAmp>0.&&b>0.){float per=1./(b+.03);
    uv+=vec2(sin(per*3.2+uTime*1.9+uv.x*22.)+sin(per*5.7-uTime*2.6+uv.x*41.)*.6,sin(per*4.1+uTime*2.2+uv.x*13.)*.35)*b*b*.0572*uAmp;}
  uv=clamp(uv,vec2(.001),vec2(.999));
  vec3 c=texture(uA,uv).rgb;if(uMix>0.)c=mix(c,texture(uB,uv).rgb,uMix);
  o=vec4(c,1);}`;

// le filet de lumière au fond de l'eau : un petit carreau qui se répète, calculé une fois par image au lieu d'une fois par pixel
const TUILE = `#version 300 es
precision highp float;
uniform float uTime,uCote;out vec4 o;
float caustic(vec2 uv,float t){
  vec2 p=mod(uv*6.2831853,6.2831853)-250.,i=p;float c=1.;
  for(int k=0;k<5;k++){float q=t*(1.-3.5/float(k+1));i=p+vec2(cos(q-i.x)+sin(q+i.y),sin(q-i.y)+cos(q+i.x));c+=1./length(vec2(p.x/(sin(i.x+q)/.005),p.y/(cos(i.y+q)/.005)));}
  c=1.17-pow(c/5.,1.4);return clamp(pow(abs(c),8.),0.,1.7);}
void main(){vec2 u=gl_FragCoord.xy/uCote;o=vec4(caustic(u,uTime*.45+3.)/1.7,caustic(u,uTime*.38+7.)/1.7,0,1);}`;

// la profondeur du lagon : elle ne bouge pas, on la calcule une seule fois
const FOND = `#version 300 es
precision highp float;
uniform vec4 uZone;out vec4 o;
float h(vec2 p){p=fract(p*vec2(123.34,456.21));p+=dot(p,p+45.32);return fract(p.x*p.y);}
float n(vec2 p){vec2 i=floor(p),f=fract(p);f=f*f*f*(f*(f*6.-15.)+10.);return mix(mix(h(i),h(i+vec2(1,0)),f.x),mix(h(i+vec2(0,1)),h(i+vec2(1,1)),f.x),f.y);}
float fbm(vec2 p){float a=.5,s=0.;for(int i=0;i<5;i++){s+=a*n(p);p=mat2(.8,.6,-.6,.8)*p*2.03;a*=.5;}return s;}
void main(){vec2 p=uZone.xy+gl_FragCoord.xy*uZone.zw;float q=fbm(p/520.+vec2(3.1,1.7)),e=fbm(p/190.+q*2.);
  o=vec4(smoothstep(.30,.70,q+(e-.5)*.22),0,0,1);}`;

const PORTE = `
uniform vec4 uPortal;uniform float uPortalR,uPart;
float porte(vec2 p,out float ombre){float d=box(p-uPortal.xy,uPortal.zw,uPortalR);ombre=1.-.35*exp(min(d,0.)/26.)*step(uPortal.z*2.,uRes.x-4.);return (1.-smoothstep(-.6,.6,d))*uPart;}
`;
const LAGON = TETE + PORTE + `
uniform sampler2D uTuile,uFond,uGrain;uniform vec4 uZone;uniform vec2 uCoteFond;uniform float uSink;
vec2 bruit(vec2 p){vec2 i=floor(p),f=fract(p);f=f*f*f*(f*(f*6.-15.)+10.);return texture(uGrain,(i+f+.5)/64.).rg;}
void main(){
  vec2 p=ici();float ombre,m=porte(p,ombre);if(m<=0.)discard;
  vec2 q=(p-uRes*.5)/uSink+vec2(720.,450.),v=p/uRes;float large=step(.8,uRes.x/uRes.y);
  float fond=.95*smoothstep(.62,.82,v.y)*(1.-large*smoothstep(.46,.80,v.x));      // l'eau est plus profonde sous le texte
  float d=clamp(texture(uFond,(q-uZone.xy)/uZone.zw/uCoteFond).r+fond,0.,1.);
  vec3 c=mix(vec3(.349,.852,.718),vec3(.047,.612,.612),smoothstep(0.,.42,d));
  c=mix(c,vec3(.002,.325,.456),smoothstep(.35,.75,d));c=mix(c,vec3(.0002,.120,.230),smoothstep(.7,1.,d));
  vec2 w=bruit(q/150.+uTime*.05)*.65+bruit(q/62.-uTime*.04)*.35-.5;
  float k=(texture(uTuile,(q+w*70.)/430.).r*.62+texture(uTuile,(q.yx-w*50.)/250.+.4).g*.38)*1.7;
  float g=bruit(q/2.6).r;
  c*=.80+.09*(g-.5)*(1.-d)+k*(.95-.40*d)*(1.-.72*fond);
  o=vec4(pow(c*ombre,vec3(.4545)),m);}`;

const CARTE = TETE + PORTE + `
uniform sampler2D uMap;uniform vec3 uCam;uniform vec2 uMapSize;
void main(){
  vec2 p=ici();float ombre,m=porte(p,ombre);if(m<=0.)discard;
  p=(p-uRes*.5)/uCam.z+uCam.xy;vec2 uv=p/uMapSize;
  vec2 w=vec2(sin(p.y*.045+uTime*1.1)+sin(p.y*.021-uTime*.7),cos(p.x*.041+uTime*.9)+cos(p.x*.019-uTime*.6));
  vec3 a=texture(uMap,uv).rgb;float sea=smoothstep(.02,.22,a.b-a.r);            // la terre ne bouge pas, l'eau oui
  o=vec4(texture(uMap,uv+w*.55*sea/uMapSize).rgb*mix(1.,ombre,.5),m);}`;

const VERRE = TETE + `
uniform sampler2D uSous;      // le bout de mer sous la plaque, avec ses réductions pour le flou
uniform vec4 uZone,uBox,uOpt,uTint;uniform vec2 uLight;uniform float uFil;
vec3 at(vec2 p,float l){vec2 u=(p-uZone.xy)/uZone.zw;u.y=1.-u.y;vec2 e=vec2(exp2(l)*.75)/vec2(textureSize(uSous,0));   // quatre lectures décalées : pas de carrés dans le flou
  return (textureLod(uSous,u+e*vec2(.7,.3),l).rgb+textureLod(uSous,u+e*vec2(-.3,.7),l).rgb+textureLod(uSous,u+e*vec2(-.7,-.3),l).rgb+textureLod(uSous,u+e*vec2(.3,-.7),l).rgb)*.25;}
void main(){
  vec2 p=ici(),v=p-uBox.xy,b=uBox.zw;float R=uOpt.x,d=box(v,b,R);
  float sh=max(box(v-vec2(b.y*.05,b.y*.20+4.),b,R),0.),drop=min(b.y*.9,60.);
  float ombre=.17*exp(-sh*sh/(drop*drop*.5))*smoothstep(-1.,1.,d);
  if(d>=1.){o=vec4(0,0,0,ombre);return;}
  vec2 g=vec2(box(v+vec2(.75,0),b,R)-box(v-vec2(.75,0),b,R),box(v+vec2(0,.75),b,R)-box(v-vec2(0,.75),b,R));g=normalize(g+1e-5);
  float t=clamp(1.+d/uOpt.y,0.,1.),bend=1.-sqrt(max(1.-t*t,0.));                 // 0 à plat, 1 au bord : le profil d'un bord rond
  vec2 r=-g*bend*uOpt.z;
  vec3 s=vec3(at(p+r*(1.-.03-.05*uFil),uOpt.w).r,at(p+r,uOpt.w).g,at(p+r*(1.035+.06*uFil),uOpt.w).b);
  s=mix(s,uTint.rgb,uTint.a);
  float lit=dot(g,uLight),haut=max(lit,0.),bas=max(-lit,0.);
  float bord=smoothstep(-2.2,-.4,d);
  s+=bord*(.10+.55*haut*haut+.28*bas*bas*bas);
  s+=pow(t,3.)*.10*haut;
  if(uFil>0.){                                                                   // en grand : l'arête prend la lumière, comme une vraie tranche de verre
    float ep=1.1+b.y*.012,arete=exp(-pow((d+ep*1.1)/ep,2.)),dedans=exp(-pow((d+uOpt.y*.42)/(uOpt.y*.16),2.));
    float onde=.72+.28*sin(p.x*.006+uTime*.35)*sin(p.x*.0137-uTime*.21);          // la lumière glisse le long du filet
    s+=uFil*(arete*(.92*pow(haut,1.5)+.62*pow(bas,1.5))*onde+dedans*(.10*haut+.16*bas)*onde);
    s*=1.-uFil*.16*exp(-pow((d+uOpt.y*.75)/(uOpt.y*.22),2.))*bas;
    s+=uFil*.05*smoothstep(b.y,-b.y,v.y);
  }
  o=vec4(s,1.-smoothstep(-.5,.5,d));}`;

export function makeStage(canvas) {
  const demande = { antialias: false, alpha: false, depth: false, stencil: false };
  let gl = canvas.getContext('webgl2', { ...demande, failIfMajorPerformanceCaveat: true }), lent = false;
  if (!gl) { gl = canvas.getContext('webgl2', demande); lent = true; }             // pas de carte graphique : tout passe par le processeur
  if (!gl) return null;
  const info = gl.getExtension('WEBGL_debug_renderer_info'); if (/swiftshader|llvmpipe|softpipe|basic render|software/i.test(String(gl.getParameter(info ? info.UNMASKED_RENDERER_WEBGL : gl.RENDERER)))) lent = true;
  const build = (fs) => {
    const pr = gl.createProgram();
    for (const [t, s] of [[gl.VERTEX_SHADER, VS], [gl.FRAGMENT_SHADER, fs]]) { const sh = gl.createShader(t); gl.shaderSource(sh, s); gl.compileShader(sh); gl.attachShader(pr, sh); pr['s' + t] = sh; }
    gl.linkProgram(pr); return { pr, u: null };
  };
  const use = (q) => {                                                            // on ne demande le résultat qu'au premier usage : la compilation se fait à côté
    if (!q.u) {
      if (!gl.getProgramParameter(q.pr, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(q.pr) + (gl.getShaderInfoLog(q.pr['s' + gl.FRAGMENT_SHADER]) || ''));
      q.u = {}; for (let i = 0, n = gl.getProgramParameter(q.pr, gl.ACTIVE_UNIFORMS); i < n; i++) { const a = gl.getActiveUniform(q.pr, i); q.u[a.name] = gl.getUniformLocation(q.pr, a.name); }
    }
    gl.useProgram(q.pr); return q.u;
  };
  const film = build(FILM), verre = build(VERRE), lagon = build(LAGON), carte = build(CARTE), tuile = build(TUILE), fond = build(FOND);
  const tex = (mip, repete) => {
    const t = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, t);
    for (const k of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, k, repete ? gl.REPEAT : gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, mip ? gl.LINEAR_MIPMAP_LINEAR : gl.LINEAR);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array([58, 72, 92, 255])); return t;
  };
  const cible = (t, w, h, f) => { gl.bindTexture(gl.TEXTURE_2D, t); gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, null); gl.bindFramebuffer(gl.FRAMEBUFFER, f); gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, t, 0); return { t, w, h, f }; };
  const M = tex(true); let w = 0, h = 0, dpr = 1, petit = null, grand = null, carreau = null, socle = null, grain = null, zone = null, mapOk = false;
  const tri = () => gl.drawArrays(gl.TRIANGLES, 0, 3), lie = (i, t) => { gl.activeTexture(gl.TEXTURE0 + i); gl.bindTexture(gl.TEXTURE_2D, t); };
  gl.bindVertexArray(gl.createVertexArray()); gl.blendFuncSeparate(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA, gl.ONE, gl.ONE);

  // Le lagon se prépare quand on s'en approche, pas au chargement
  function prepareLagon(cote) {
    if (!grain) { grain = tex(false, true); const b = new Uint8Array(64 * 64 * 4); let g = 7; for (let i = 0; i < b.length; i++) { g = (g * 1103515245 + 12345) & 0x7fffffff; b[i] = g >> 16; } gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 64, 64, 0, gl.RGBA, gl.UNSIGNED_BYTE, b); }
    if (!carreau) carreau = cible(tex(true, true), cote, cote, gl.createFramebuffer());
    if (!socle) {
      const lw = w / .40, lh = h / .40, k = 5; socle = cible(tex(), Math.ceil(lw / k), Math.ceil(lh / k), gl.createFramebuffer()); zone = [720 - lw / 2, 450 - lh / 2, k, k];
      gl.disable(gl.BLEND); gl.viewport(0, 0, socle.w, socle.h); const u = use(fond); gl.uniform4f(u.uZone, ...zone); tri();
    }
  }
  function monde(s, vue) {                                                        // le même dessin, pour l'écran ou pour le petit bout sous le verre
    const plein = s.portal && s.portal.plein; gl.disable(gl.BLEND);
    if (!plein) { const u = use(film); lie(0, s.a); lie(1, s.b || s.a); gl.uniform1i(u.uA, 0); gl.uniform1i(u.uB, 1); gl.uniform4f(u.uVue, ...vue); gl.uniform2f(u.uRes, w, h); gl.uniform1f(u.uTime, s.time); gl.uniform1f(u.uMix, s.b ? s.mix : 0); gl.uniform2f(u.uFs, s.film[0], s.film[1]); gl.uniform1f(u.uHz, s.horizon); gl.uniform1f(u.uAmp, s.amp); tri(); }
    if (!s.portal) return; const p = s.portal;
    const commun = (u, part) => { gl.uniform4f(u.uVue, ...vue); gl.uniform2f(u.uRes, w, h); gl.uniform1f(u.uTime, s.time); gl.uniform4f(u.uPortal, p.x, p.y, p.w / 2, p.h / 2); gl.uniform1f(u.uPortalR, p.r); gl.uniform1f(u.uPart, part); };
    const l = mapOk ? s.lagoon : 1;
    if (l > 0) { if (!plein) gl.enable(gl.BLEND); const u = use(lagon); lie(0, carreau.t); lie(1, socle.t); lie(2, grain); gl.uniform1i(u.uTuile, 0); gl.uniform1i(u.uFond, 1); gl.uniform1i(u.uGrain, 2); gl.uniform4f(u.uZone, ...zone); gl.uniform2f(u.uCoteFond, socle.w, socle.h); gl.uniform1f(u.uSink, s.sink); commun(u, 1); tri(); }
    if (l < 1) { gl[l > 0 || !plein ? 'enable' : 'disable'](gl.BLEND); const u = use(carte); lie(0, M); gl.uniform1i(u.uMap, 0); gl.uniform3f(u.uCam, ...s.cam); gl.uniform2f(u.uMapSize, ...s.mapSize); commun(u, 1 - l); tri(); }
  }
  return {
    gl, lent, tex,
    size(W_, H_, D) { if (W_ !== w || H_ !== h) { if (socle) { gl.deleteTexture(socle.t); gl.deleteFramebuffer(socle.f); } socle = null; } w = W_; h = H_; dpr = D; canvas.width = Math.round(w * D); canvas.height = Math.round(h * D); for (const c of [petit, grand]) if (c) { gl.deleteTexture(c.t); gl.deleteFramebuffer(c.f); } petit = grand = null; },
    pose(t, img, mip) { lie(0, t); gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, img); if (mip) gl.generateMipmap(gl.TEXTURE_2D); },
    map(img) { this.pose(M, img, true); mapOk = true; },
    echauffe() { prepareLagon(this.cote || 384); },
    draw(s) {
      const v = s.glass, g = v && v.fil > 0;
      if (s.portal && (s.lagoon > 0 || !mapOk)) { prepareLagon(this.cote || 384); if (!lent || !carreau.fait) { carreau.fait = true; gl.disable(gl.BLEND); gl.bindFramebuffer(gl.FRAMEBUFFER, carreau.f); gl.viewport(0, 0, carreau.w, carreau.h); const u = use(tuile); gl.uniform1f(u.uTime, s.time); gl.uniform1f(u.uCote, carreau.w); tri(); lie(0, carreau.t); gl.generateMipmap(gl.TEXTURE_2D); } }
      let zx, zy, zw, zh, c;
      if (v) {
        zx = Math.max(v.x - v.w / 2 - 14, -24); zy = v.y - v.h / 2 - 14; zw = Math.min(v.x + v.w / 2 + 14, w + 24) - zx; zh = v.h + 28;
        if (g) c = grand ||= cible(tex(true), Math.ceil((w + 48) * Math.min(1, dpr) * .8), Math.ceil(220 * Math.min(1, dpr) * .8), gl.createFramebuffer()); else { const a = Math.ceil(zw * .5), b = Math.ceil(zh * .5); if (petit && (petit.w !== a || petit.h !== b)) { gl.deleteTexture(petit.t); gl.deleteFramebuffer(petit.f); petit = null; } c = petit ||= cible(tex(true), a, b, gl.createFramebuffer()); }
        gl.bindFramebuffer(gl.FRAMEBUFFER, c.f); gl.viewport(0, 0, c.w, c.h); monde(s, [zx, zy + zh, c.w / zw, c.h / zh]); lie(0, c.t); gl.generateMipmap(gl.TEXTURE_2D);
      }
      gl.bindFramebuffer(gl.FRAMEBUFFER, null); gl.viewport(0, 0, canvas.width, canvas.height); monde(s, [0, h, dpr, dpr]);
      if (!v) return;
      const m = Math.min(v.h * .55, 70) + 8, x0 = Math.max(0, Math.floor((v.x - v.w / 2 - m) * dpr)), y0 = Math.max(0, Math.floor((h - v.y - v.h / 2 - m * 1.3) * dpr));
      gl.enable(gl.SCISSOR_TEST); gl.scissor(x0, y0, Math.min(canvas.width - x0, Math.ceil((v.w + 2 * m) * dpr)), Math.ceil((v.h + 2.3 * m) * dpr));
      gl.enable(gl.BLEND); const u = use(verre); lie(0, c.t); gl.uniform1i(u.uSous, 0); gl.uniform4f(u.uVue, 0, h, dpr, dpr); gl.uniform1f(u.uTime, s.time); gl.uniform4f(u.uZone, zx, zy, zw, zh);
      gl.uniform4f(u.uBox, v.x, v.y, v.w / 2, v.h / 2); gl.uniform4f(u.uOpt, v.r, v.rim, v.bend, Math.max(0, v.blur + Math.log2(c.h / zh))); gl.uniform4f(u.uTint, ...v.tint); gl.uniform2f(u.uLight, ...s.light); gl.uniform1f(u.uFil, v.fil); tri();
      gl.disable(gl.SCISSOR_TEST);
    },
  };
}
