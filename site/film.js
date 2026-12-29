// Les passages entre deux scènes : une petite vidéo chacun, avec son double à l'envers. Elle est entière en mémoire avant de
// servir, et c'est le décodeur vidéo de l'appareil qui travaille : la page n'a plus qu'à poser l'image du moment.
const attend = (v, quoi, ms) => new Promise((ok, non) => { const t = setTimeout(() => non(quoi), ms); v.addEventListener(quoi, () => { clearTimeout(t); ok(); }, { once: true }); v.addEventListener('error', () => { clearTimeout(t); non('illisible'); }, { once: true }); });
const pomme = /iP(hone|ad|od)/.test(navigator.userAgent) || (/Macintosh/.test(navigator.userAgent) && navigator.maxTouchPoints > 1);

export function projecteur(haut) {
  const lettre = haut ? 'm' : 'f', brut = new Map(), pret = new Map(); let ferme = false, voulus = [], occupe = false;
  const charge = (c) => { if (!brut.has(c)) brut.set(c, fetch(new URL(`film/2/${lettre}${c}.mp4`, import.meta.url)).then((r) => { if (!r.ok) throw new Error(c + ' ' + r.status); return r.blob(); }).then((b) => URL.createObjectURL(b)).catch((e) => { brut.delete(c); throw e; })); return brut.get(c); };
  const lache = (o) => { o.mort = true; o.v.pause(); o.v.removeAttribute('src'); o.v.load(); };
  async function prepare(c) {
    const v = document.createElement('video'); v.muted = v.defaultMuted = v.playsInline = true; v.setAttribute('playsinline', ''); v.preload = 'auto'; v.disableRemotePlayback = true;
    const url = await charge(c); if (ferme || !voulus.includes(c)) return; const o = { v, mort: false }, ok = attend(v, pomme ? 'loadedmetadata' : 'loadeddata', 5000); v.src = url; v.load(); await ok;
    if (pomme) { try { await v.play(); v.pause(); v.currentTime = 0; } catch { /* économie d'énergie : on essaiera au geste */ } }   // l'iPhone ne prépare la première image que si on lui demande de jouer
    if (ferme || !voulus.includes(c)) lache(o); else pret.set(c, o);
  }
  async function suite() { if (occupe) return; occupe = true; try { for (const c of [...voulus]) if (!ferme && voulus.includes(c) && !pret.has(c)) await prepare(c).catch(() => {}); } finally { occupe = false; } if (!ferme && voulus.some((c) => !pret.has(c) && brut.has(c))) suite(); }
  return {
    garde(liste, ensuite = []) { voulus = liste; for (const [c, o] of pret) if (!liste.includes(c)) { pret.delete(c); lache(o); } suite().then(() => ensuite.forEach((c) => charge(c).catch(() => {}))); },
    charge: (c) => charge(c).catch(() => {}),
    a: (c) => pret.has(c),
    apercu: () => { for (const o of pret.values()) if (o.v.readyState >= 2) return o.v; return null; },
    lance(c, vitesse) {
      const o = pret.get(c); if (!o) return null; pret.delete(c); const v = o.v, L = { v, t: 0, neuf: false, parti: false, mort: false };
      if (v.requestVideoFrameCallback) { const vu = (_, m) => { L.t = m.mediaTime; L.neuf = L.parti = true; if (!L.mort) v.requestVideoFrameCallback(vu); }; v.requestVideoFrameCallback(vu); }
      else L.sonde = () => { if (v.readyState >= 2 && v.currentTime !== L.t && !L.mort) { L.t = v.currentTime; L.neuf = L.parti = true; } };
      v.addEventListener('ended', () => { L.t = v.duration; L.neuf = true; }, { once: true });
      L.vitesse = (x) => { if (Math.abs(v.playbackRate - x) > .01) v.playbackRate = x; }; L.vitesse(vitesse); L.fin = () => { L.mort = true; lache(o); };
      v.play().catch(() => { L.mort = true; }); return L;
    },
    get etat() { return { prets: [...pret.keys()], memoire: brut.size }; },
    fermer() { ferme = true; for (const o of pret.values()) lache(o); pret.clear(); for (const p of brut.values()) p.then((u) => URL.revokeObjectURL(u), () => {}); },
  };
}
