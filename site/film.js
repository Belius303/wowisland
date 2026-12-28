// Le film de la mer : une vidéo découpée en groupes de huit images, décodés par WebCodecs autour de l'instant regardé
// et gardés en textures. Sans WebCodecs (vieux Safari, Firefox mobile), les mêmes scènes viennent d'images WebP, moins denses.
const lire = (u, genre) => fetch(u).then((r) => { if (!r.ok) throw new Error(u + ' ' + r.status); return r[genre](); });

async function video(noms) {
  if (!('VideoDecoder' in self) || !('EncodedVideoChunk' in self)) return null;
  for (const nom of noms) {
    try {
      const d = await lire(`film/${nom}.json`, 'json'), config = { codec: d.codec, codedWidth: d.w, codedHeight: d.h };
      if (d.desc) config.description = Uint8Array.from(atob(d.desc), (c) => c.charCodeAt(0));
      if ((await VideoDecoder.isConfigSupported(config)).supported) return { ...d, nom, config };
    } catch { /* format suivant */ }
  }
  return null;
}

export async function ouvrirFilm(gl, haut, secours = false) {
  const p = haut ? 'm' : 'p', v = secours ? null : await video(haut ? ['m-avc'] : ['p-av1', 'p-avc']);
  let N, groupes = [], morceaux = [];                                  // N : numéro de demi-image de chaque image, croissant
  if (v) {
    N = v.n; let vu = 0, pos = 0;
    v.g.forEach((g, i) => { const m = Math.floor(i / v.par); if (i % v.par === 0) { morceaux.push({ url: `film/${v.nom}-${String(m).padStart(2, '0')}.bin` }); pos = 0; }
      groupes.push({ m, de: vu, a: vu + g.length, ech: g.map(([t, r]) => { const e = [pos, t, r]; pos += t; return e; }) }); vu += g.length; });
  } else {
    N = Array.from({ length: 149 }, (_, i) => i * 4);
    N.forEach((n, i) => { morceaux.push({ url: `film/${p}${String(n).padStart(4, '0')}.webp` }); groupes.push({ m: i, de: i, a: i + 1 }); });
  }
  const groupeDe = new Int16Array(N.length); groupes.forEach((g, k) => groupeDe.fill(k, g.de, g.a));
  const PLACE = v ? 26 : 14, tex = new Map(), libres = []; let ici = 0, sens = 1, montre = [-1, -1], voulus = [0], ferme = false, occupe = false, dec = null, parBitmap = false, casse = 0, atelier = null; const inverse = new WeakSet();   // textures dont le rouge et le bleu sont échangés

  // ── Textures ──
  const texture = () => {
    if (libres.length) return libres.pop();
    if (tex.size >= PLACE) { let loin = -1, d = -1; for (const k of tex.keys()) { const e = Math.abs(k - ici) + (voulus.includes(groupeDe[k]) ? 0 : 1e4); if (k !== montre[0] && k !== montre[1] && e > d) { d = e; loin = k; } } if (loin >= 0) { const t = tex.get(loin); tex.delete(loin); return t; } }
    const t = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, t);
    for (const k of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, k, gl.CLAMP_TO_EDGE);
    for (const k of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, k, gl.LINEAR);
    return t;
  };
  const poser = (i, img) => { if (ferme || tex.has(i)) return; const t = texture(); inverse.delete(t); gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, t); gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, img); tex.set(i, t); };

  const poserOctets = ({ i, b, pas, w, h, bgr }) => { if (ferme || tex.has(i)) return; const t = texture(); inverse[bgr ? 'add' : 'delete'](t); gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, t); gl.pixelStorei(gl.UNPACK_ROW_LENGTH, pas); gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(b)); gl.pixelStorei(gl.UNPACK_ROW_LENGTH, 0); tex.set(i, t); };

  // ── Décodage, un groupe à la fois, toujours le plus utile ──
  const bitmaps = [];
  const sortie = (f) => { const i = Math.round(f.timestamp / 1000);
    if (!atelier && /^(BGR|RGB)/.test(f.format || '')) { try { atelier = new Worker('film-atelier.js'); atelier.onerror = () => { atelier = false; casse++; }; } catch { atelier = false; } }
    if (!parBitmap) { try { poser(i, f); f.close(); return; } catch { parBitmap = true; } }
    bitmaps.push(createImageBitmap(f).then((b) => { poser(i, b); b.close(); }).finally(() => f.close())); };
  async function decoder(g) {
    const m = morceaux[g.m];
    if (!v) { const b = await createImageBitmap(m.brut); poser(g.de, b); b.close(); return; }
    if (atelier) {
      const [d] = g.ech[0], fin = g.ech.at(-1), brut = m.brut.slice(d, fin[0] + fin[1]);
      return new Promise((ok) => { const t = setTimeout(() => { casse++; atelier = false; ok(); }, 4000);
        atelier.onmessage = ({ data }) => { if (!data.fin) { poserOctets(data); atelier.postMessage({ rendu: data.b }, [data.b]); return; } if (data.casse) casse++; clearTimeout(t); ok(); };
        atelier.postMessage({ config: v.config, ech: g.ech.map(([o, n, r]) => [o - d, n, r]), brut }, [brut]); });
    }
    if (!dec || dec.state === 'closed') { dec = new VideoDecoder({ output: sortie, error: () => { casse++; } }); dec.configure(v.config); }
    g.ech.forEach(([o, t, r], k) => dec.decode(new EncodedVideoChunk({ type: k ? 'delta' : 'key', timestamp: r * 1000, data: new Uint8Array(m.brut, o, t) })));
    await dec.flush(); if (bitmaps.length) await Promise.all(bitmaps.splice(0));
  }
  const complet = (g) => { for (let i = g.de; i < g.a; i++) if (!tex.has(i)) return false; return true; };
  async function pomper() {
    if (occupe || ferme) return; occupe = true;
    try { for (let tours = 0; tours < 40 && !ferme; tours++) { const g = voulus.map((k) => groupes[k]).find((x) => x && morceaux[x.m].brut && !complet(x)); if (!g) break; await decoder(g); } } catch { casse++; } finally { occupe = false; }
    if (casse > 3 && v && !ferme) { film.enPanne = true; }              // le décodeur refuse : l'appelant rouvre en images
  }

  // ── Chargement : ce qu'on regarde d'abord, puis le reste de la journée ──
  let enVol = 0;
  function charger() {
    while (enVol < 3 && !ferme) {
      let k = voulus.map((x) => groupes[x]?.m).find((m) => m !== undefined && !morceaux[m].pris);
      if (k === undefined) { const c = groupes[groupeDe[ici]].m, reste = morceaux.map((_, i) => i).filter((i) => !morceaux[i].pris); if (!reste.length) return; k = reste.sort((a, b) => (v ? 0 : (a % 8 ? 1 : 0) - (b % 8 ? 1 : 0)) || Math.abs(a - c) - Math.abs(b - c) || b - a)[0]; }
      const m = morceaux[k]; m.pris = true; enVol++;
      lire(m.url, v ? 'arrayBuffer' : 'blob').then((b) => { m.brut = b; pomper(); }, () => { m.essais = (m.essais || 0) + 1; if (m.essais < 4) setTimeout(() => { m.pris = false; charger(); }, 1200 * m.essais); }).finally(() => { enVol--; charger(); });
    }
  }

  const film = {
    taille: haut ? [780, 1690] : [1600, 1000], enPanne: false, genre: v ? v.nom : 'images',
    // f : demi-image voulue, avec décimales. Rend deux textures et leur mélange, ou null tant que rien n'est prêt.
    image(f) {
      let a = 0, b = N.length - 1; while (a < b) { const c = (a + b + 1) >> 1; if (N[c] <= f) a = c; else b = c - 1; }
      const j = Math.min(N.length - 1, a + 1); if (a !== ici) { sens = a > ici ? 1 : -1; ici = a; }
      const g = groupeDe[a], h = groupeDe[j]; voulus = v ? [...new Set([g, h, g + sens, g - sens])].filter((k) => groupes[k]) : [0, 1, sens, 2 * sens, 3 * sens, 4 * sens, -sens, -2 * sens].map((d) => a + d).filter((k) => groupes[k]);
      charger(); pomper();
      if (tex.has(a) && tex.has(j)) { montre = [a, j]; const m = j === a ? 0 : (f - N[a]) / (N[j] - N[a]), t = Math.min(1, Math.max(0, (m - .5) * 3 + .5)); const x = tex.get(a), y = tex.get(j); return { a: x, b: y, mix: t * t * (3 - 2 * t), n: f, bgr: [inverse.has(x), inverse.has(y)] }; }
      let best = -1; for (const k of tex.keys()) if (best < 0 || Math.abs(k - a) < Math.abs(best - a)) best = k;
      if (best < 0) return null; montre = [best, best]; const t = tex.get(best); return { a: t, b: t, mix: 0, n: N[best], bgr: [inverse.has(t), inverse.has(t)] };
    },
    exact(f) { let a = 0; while (a < N.length - 1 && N[a + 1] <= f) a++; return tex.has(a) && tex.has(Math.min(N.length - 1, a + 1)); },
    get etat() { return { genre: film.genre, charges: morceaux.filter((m) => m.brut).length, sur: morceaux.length, textures: tex.size, casse, parBitmap, atelier: !!atelier }; },
    fermer() { ferme = true; if (atelier) atelier.terminate(); try { dec?.close(); } catch { /* déjà fermé */ } for (const t of [...tex.values(), ...libres]) gl.deleteTexture(t); tex.clear(); },
  };
  charger();
  return film;
}
