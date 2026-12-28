// Le décor (film, lagon, archipel) et le verre qui le plie. Une seule toile, deux passes :
// 1. le monde, dessiné dans une texture ; 2. l'écran, où chaque plaque de verre relit cette texture en la courbant.
const VS = `#version 300 es
void main(){vec2 p=vec2((gl_VertexID<<1)&2,gl_VertexID&2);gl_Position=vec4(p*2.-1.,0,1);}`;

const WORLD = `#version 300 es
precision highp float;
uniform vec2 uRes;            // px css
uniform float uDpr,uTime,uMix,uHz;uniform vec2 uFs,uBgr;
uniform sampler2D uA,uB,uMap,uEau;
uniform vec4 uPortal;         // centre x,y et demi-tailles ; le deuxième monde vit dedans
uniform float uPortalR,uPortalOn;
uniform vec3 uCam;            // centre de l'archipel (px de carte) et zoom
uniform float uLagoon;        // 1 lagon, 0 archipel
uniform vec2 uMapSize;
out vec4 o;
vec3 lin(vec3 c){return pow(c,vec3(2.2));}
vec3 map(vec2 p){
  vec2 uv=p/uMapSize;
  vec2 w=vec2(sin(p.y*.045+uTime*1.1)+sin(p.y*.021-uTime*.7),cos(p.x*.041+uTime*.9)+cos(p.x*.019-uTime*.6));
  vec3 a=texture(uMap,uv).rgb;float sea=smoothstep(.02,.22,a.b-a.r);            // la terre ne bouge pas, l'eau oui
  return lin(texture(uMap,uv+w*.55*sea/uMapSize).rgb);}
vec2 cover(vec2 p){float s=max(uRes.x/uFs.x,uRes.y/uFs.y);vec2 q=(p-uRes*.5)/s;return q/uFs+.5;}
vec3 film(vec2 p){
  vec2 uv=cover(p);float b=max(uv.y-uHz,0.);
  float a=b*b*26.;float per=1./(b+.03);
  uv+=vec2(sin(per*3.2+uTime*1.9+uv.x*22.)+sin(per*5.7-uTime*2.6+uv.x*41.)*.6,sin(per*4.1+uTime*2.2+uv.x*13.)*.35)*a*.0022;
  uv=clamp(uv,vec2(.001),vec2(.999));
  vec3 a1=texture(uA,uv).rgb,b1=texture(uB,uv).rgb;
  return lin(mix(mix(a1,a1.bgr,uBgr.x),mix(b1,b1.bgr,uBgr.y),uMix));}
float box(vec2 p,vec2 b,float r){vec2 q=abs(p)-b+r;return length(max(q,0.))+min(max(q.x,q.y),0.)-r;}
void main(){
  vec2 p=vec2(gl_FragCoord.x,uRes.y*uDpr-gl_FragCoord.y)/uDpr;vec3 c=vec3(0);float m=0.;
  if(uPortalOn>.5){float d=box(p-uPortal.xy,uPortal.zw,uPortalR);m=1.-smoothstep(-.6,.6,d);
    if(m>0.){vec2 q=(p-uRes*.5);vec3 a=vec3(0),b=vec3(0);
      if(uLagoon>0.)a=lin(texture(uEau,vec2(p.x,uRes.y-p.y)/uRes).rgb);
      if(uLagoon<1.)b=map(q/uCam.z+uCam.xy);
      c=mix(b,a,uLagoon);
      float e=exp(min(d,0.)/26.);c*=1.-.35*e*step(uPortal.z*2.,uRes.x-4.);}}
  if(m<1.)c=mix(film(p),c,m);
  o=vec4(pow(c,vec3(1./2.2)),1.);}`;

// le lagon, calculé aux six dixièmes de la finesse : c'est lui qui coûte
const EAU = `#version 300 es
precision highp float;
uniform vec2 uRes;uniform float uDpr,uTime,uSink;
out vec4 o;
float h(vec2 p){p=fract(p*vec2(123.34,456.21));p+=dot(p,p+45.32);return fract(p.x*p.y);}
float n(vec2 p){vec2 i=floor(p),f=fract(p);f=f*f*f*(f*(f*6.-15.)+10.);return mix(mix(h(i),h(i+vec2(1,0)),f.x),mix(h(i+vec2(0,1)),h(i+vec2(1,1)),f.x),f.y);}
float fbm(vec2 p){float a=.5,s=0.;for(int i=0;i<5;i++){s+=a*n(p);p=mat2(.8,.6,-.6,.8)*p*2.03;a*=.5;}return s;}
float caustic(vec2 uv,float t){
  vec2 p=mod(uv*6.2831853,6.2831853)-250.,i=p;float c=1.;
  for(int k=0;k<5;k++){float q=t*(1.-3.5/float(k+1));i=p+vec2(cos(q-i.x)+sin(q+i.y),sin(q-i.y)+cos(q+i.x));c+=1./length(vec2(p.x/(sin(i.x+q)/.005),p.y/(cos(i.y+q)/.005)));}
  c=1.17-pow(c/5.,1.4);return clamp(pow(abs(c),8.),0.,1.7);}
vec3 lin(vec3 c){return pow(c,vec3(2.2));}
vec3 lagoon(vec2 p,float fond){
  float q=fbm(p/520.+vec2(3.1,1.7)),e=fbm(p/190.+q*2.);
  float d=clamp(smoothstep(.30,.70,q+(e-.5)*.22)+fond,0.,1.);
  vec3 c=mix(lin(vec3(.62,.93,.86)),lin(vec3(.25,.80,.80)),smoothstep(0.,.42,d));
  c=mix(c,lin(vec3(.06,.60,.70)),smoothstep(.35,.75,d));c=mix(c,lin(vec3(.02,.42,.58)),smoothstep(.7,1.,d));
  vec2 w=vec2(n(p/150.+uTime*.05)*.65+n(p/62.-uTime*.04)*.35,n(p/150.+7.-uTime*.05)*.65+n(p/62.+3.+uTime*.04)*.35)-.5;
  float k=caustic((p+w*70.)/430.,uTime*.45+3.)*.62+caustic((p.yx-w*50.)/250.+.4,uTime*.38+7.)*.38;
  float g=n(p/2.6)*.5+n(p/7.)*.5;
  c*=.80+.09*(g-.5)*(1.-d)+k*(.95-.40*d);
  return c;}
void main(){
  vec2 p=vec2(gl_FragCoord.x,uRes.y*uDpr-gl_FragCoord.y)/uDpr,q=p-uRes*.5,v=p/uRes;float large=step(.8,uRes.x/uRes.y);
  o=vec4(pow(lagoon(q/uSink+vec2(720.,450.),.95*smoothstep(.66,.84,v.y)*(1.-large*smoothstep(.40,.72,v.x))),vec3(1./2.2)),1.);}`;

const GLASS = `#version 300 es
precision highp float;
#define N 6
uniform vec2 uRes;uniform float uDpr;
uniform sampler2D uW,uFlou;      // l'écran, et le même en deux fois plus petit pour les flous
uniform int uN;
uniform vec4 uBox[N];         // centre, demi-tailles
uniform vec4 uOpt[N];         // rayon, courbure du bord (px), force, flou
uniform vec4 uTint[N];        // couleur et part
uniform vec2 uLight;
out vec4 o;
float box(vec2 p,vec2 b,float r){vec2 q=abs(p)-b+r;return length(max(q,0.))+min(max(q.x,q.y),0.)-r;}
vec3 at(vec2 p,float l){vec2 u=clamp(p/uRes,vec2(.002),vec2(.998));u.y=1.-u.y;
  if(l<.05)return texture(uW,u).rgb;
  float s=exp2(l)*.75;vec2 e=vec2(s)/(uRes*uDpr);vec3 c=vec3(0);     // quatre mipmaps décalés : pas de carrés dans le flou
  l-=1.;c+=textureLod(uFlou,u+e*vec2(.7,.3),l).rgb+textureLod(uFlou,u+e*vec2(-.3,.7),l).rgb+textureLod(uFlou,u+e*vec2(-.7,-.3),l).rgb+textureLod(uFlou,u+e*vec2(.3,-.7),l).rgb;return c*.25;}
void main(){
  vec2 p=vec2(gl_FragCoord.x,uRes.y*uDpr-gl_FragCoord.y)/uDpr;vec3 c=at(p,0.);
  for(int i=0;i<N;i++){if(i>=uN)break;
    vec4 b=uBox[i],q=uOpt[i];vec2 v=p-b.xy;float d=box(v,b.zw,q.x);
    float sh=box(v-vec2(b.w*.05,b.w*.20+4.),b.zw,q.x);float drop=min(b.w*.9,60.);
    c*=1.-.17*exp(-max(sh,0.)*max(sh,0.)/(drop*drop*.5))*smoothstep(-1.,1.,d);
    if(d<1.){
      vec2 g=vec2(box(v+vec2(.75,0),b.zw,q.x)-box(v-vec2(.75,0),b.zw,q.x),box(v+vec2(0,.75),b.zw,q.x)-box(v-vec2(0,.75),b.zw,q.x));g=normalize(g+1e-5);
      float t=clamp(1.+d/q.y,0.,1.);                         // 0 à plat, 1 au bord
      float bend=1.-sqrt(max(1.-t*t,0.));                    // profil d'un bord rond
      vec2 r=-g*bend*q.z;
      vec3 s=vec3(at(p+r*.97,q.w).r,at(p+r,q.w).g,at(p+r*1.035,q.w).b);
      s=mix(s,uTint[i].rgb,uTint[i].a);
      float lit=dot(g,uLight);float edge=smoothstep(-2.2,-.4,d);
      s+=edge*(.10+.55*pow(max(lit,0.),2.)+.28*pow(max(-lit,0.),3.));
      s+=pow(t,3.)*.10*max(lit,0.);
      c=mix(c,s,1.-smoothstep(-.5,.5,d));}}
  o=vec4(c+(fract(52.9829189*fract(dot(gl_FragCoord.xy,vec2(.06711056,.00583715))))-.5)/255.,1.);}`;

export function makeStage(canvas) {
  const gl = canvas.getContext('webgl2', { antialias: false, alpha: false, powerPreference: 'high-performance' });
  if (!gl) return null;
  const build = (fs) => {
    const pr = gl.createProgram();
    for (const [t, s] of [[gl.VERTEX_SHADER, VS], [gl.FRAGMENT_SHADER, fs]]) {
      const sh = gl.createShader(t); gl.shaderSource(sh, s); gl.compileShader(sh);
      if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(sh));
      gl.attachShader(pr, sh);
    }
    gl.linkProgram(pr);
    const u = {}; const n = gl.getProgramParameter(pr, gl.ACTIVE_UNIFORMS);
    for (let i = 0; i < n; i++) { const a = gl.getActiveUniform(pr, i); u[a.name.replace('[0]', '')] = gl.getUniformLocation(pr, a.name); }
    return { pr, u };
  };
  const world = build(WORLD), glass = build(GLASS), eau = build(EAU), FIN_EAU = .6;
  const tex = (mip) => {
    const t = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, t);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, mip ? gl.LINEAR_MIPMAP_LINEAR : gl.LINEAR);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGB, 1, 1, 0, gl.RGB, gl.UNSIGNED_BYTE, new Uint8Array([120, 90, 80]));
    return t;
  };
  const vide = tex(), M = tex(true), W = tex(), L = tex(), Q = tex(true), [fbo, fboL, fboQ] = [0, 0, 0].map(() => gl.createFramebuffer()); let lw = 1, lh = 1, qw = 1, qh = 1;
  let w = 0, h = 0, dpr = 1;
  const held = new Map();
  const put = (t, img, mip) => {
    if (held.get(t) === img) return;
    held.set(t, img); gl.bindTexture(gl.TEXTURE_2D, t);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGB, gl.RGB, gl.UNSIGNED_BYTE, img);
    if (mip) gl.generateMipmap(gl.TEXTURE_2D);
  };
  gl.bindVertexArray(gl.createVertexArray());
  return {
    gl,
    size(W_, H_, D) {
      w = W_; h = H_; dpr = D; canvas.width = Math.round(w * dpr); canvas.height = Math.round(h * dpr);
      gl.bindTexture(gl.TEXTURE_2D, W); gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, canvas.width, canvas.height, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
      lw = Math.ceil(canvas.width * FIN_EAU); lh = Math.ceil(canvas.height * FIN_EAU); qw = canvas.width >> 1; qh = canvas.height >> 1;
      for (const [t, a, b] of [[L, lw, lh], [Q, qw, qh]]) { gl.bindTexture(gl.TEXTURE_2D, t); gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, a, b, 0, gl.RGBA, gl.UNSIGNED_BYTE, null); }
      for (const [f, t] of [[fbo, W], [fboL, L], [fboQ, Q]]) { gl.bindFramebuffer(gl.FRAMEBUFFER, f); gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, t, 0); }
    },
    map(img) { put(M, img, true); },
    draw(s) {
      const A = s.a || vide, B = s.b || A;
      if (s.portal && s.lagoon > 0) { gl.viewport(0, 0, lw, lh); gl.bindFramebuffer(gl.FRAMEBUFFER, fboL); gl.useProgram(eau.pr); const e = eau.u; gl.uniform2f(e.uRes, w, h); gl.uniform1f(e.uDpr, lh / h); gl.uniform1f(e.uTime, s.time); gl.uniform1f(e.uSink, s.sink || 1); gl.drawArrays(gl.TRIANGLES, 0, 3); }
      gl.viewport(0, 0, canvas.width, canvas.height);
      gl.bindFramebuffer(gl.FRAMEBUFFER, fbo); gl.useProgram(world.pr); const u = world.u;
      [A, B, M, L].forEach((t, i) => { gl.activeTexture(gl.TEXTURE0 + i); gl.bindTexture(gl.TEXTURE_2D, t); });
      gl.uniform1i(u.uA, 0); gl.uniform1i(u.uB, 1); gl.uniform1i(u.uMap, 2); gl.uniform1i(u.uEau, 3);
      gl.uniform2f(u.uRes, w, h); gl.uniform1f(u.uDpr, dpr); gl.uniform1f(u.uTime, s.time); gl.uniform1f(u.uMix, s.mix || 0); gl.uniform2f(u.uFs, ...(s.film || [1600, 1000])); gl.uniform2f(u.uBgr, +!!s.bgr?.[0], +!!s.bgr?.[1]); gl.uniform1f(u.uHz, s.horizon || .684);
      const p = s.portal; gl.uniform1f(u.uPortalOn, p ? 1 : 0); if (p) { gl.uniform4f(u.uPortal, p.x, p.y, p.w / 2, p.h / 2); gl.uniform1f(u.uPortalR, p.r); }
      gl.uniform3f(u.uCam, s.cam[0], s.cam[1], s.cam[2]); gl.uniform1f(u.uLagoon, s.lagoon); gl.uniform2f(u.uMapSize, s.mapSize[0], s.mapSize[1]);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      gl.bindFramebuffer(gl.READ_FRAMEBUFFER, fbo); gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, fboQ); gl.blitFramebuffer(0, 0, canvas.width, canvas.height, 0, 0, qw, qh, gl.COLOR_BUFFER_BIT, gl.LINEAR);
      gl.activeTexture(gl.TEXTURE1); gl.bindTexture(gl.TEXTURE_2D, Q); gl.generateMipmap(gl.TEXTURE_2D); gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, W);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null); gl.useProgram(glass.pr); const v = glass.u, g = s.glass || [];
      gl.uniform1i(v.uW, 0); gl.uniform1i(v.uFlou, 1); gl.uniform2f(v.uRes, w, h); gl.uniform1f(v.uDpr, dpr); gl.uniform1i(v.uN, g.length); gl.uniform2f(v.uLight, s.light[0], s.light[1]);
      if (g.length) {
        gl.uniform4fv(v.uBox, g.flatMap((b) => [b.x, b.y, b.w / 2, b.h / 2]));
        gl.uniform4fv(v.uOpt, g.flatMap((b) => [b.r, b.rim, b.bend, b.blur]));
        gl.uniform4fv(v.uTint, g.flatMap((b) => b.tint));
      }
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    },
  };
}
