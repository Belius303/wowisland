// Un geste, une scène. Molette, pavé tactile, doigt ou clavier : on rend « suivante » ou « précédente », une fois par geste.
export function gestes({ demande, tire, zoome }) {
  let dernier = 0, sens = 0, somme = 0, pris = false, moyenne = 0, crans = 0, quand = 0;
  addEventListener('wheel', (e) => {
    if (e.ctrlKey) return; e.preventDefault();
    const d = e.deltaY * (e.deltaMode === 1 ? 33 : e.deltaMode === 2 ? innerHeight : 1); if (!d || Math.abs(e.deltaX) > Math.abs(d)) return;
    const t = e.timeStamp, trou = t - dernier, f = Math.abs(d), s = Math.sign(d); dernier = t;
    // l'élan d'un pavé tactile ne fait que diminuer : un silence, un demi-tour ou une reprise de force est un nouveau geste
    const nouveau = trou > 150 || s !== sens || (f > moyenne * 1.6 + 10 && t - quand > 260);
    crans = e.wheelDeltaY && e.wheelDeltaY % 120 === 0 && f >= 60 ? crans + 1 : 0;
    if (nouveau) { pris = false; somme = 0; moyenne = f; crans = Math.min(crans, 1); } else moyenne += (f - moyenne) * .3;
    sens = s; if (!pris) somme += d;
    if ((!pris && Math.abs(somme) >= 12) || (pris && crans > 4 && t - quand > 700)) { pris = true; quand = t; demande(s); }
  }, { passive: false });

  let doigt = null;
  addEventListener('touchstart', (e) => { doigt = e.touches.length === 1 && !zoome() ? { x: e.touches[0].clientX, y: e.touches[0].clientY, quoi: '' } : null; }, { passive: true });
  addEventListener('touchmove', (e) => {
    if (!doigt || e.touches.length > 1) { doigt = null; return; } if (e.cancelable) e.preventDefault();
    const x = e.touches[0].clientX - doigt.x, y = e.touches[0].clientY - doigt.y;
    if (!doigt.quoi && Math.hypot(x, y) > 18) { doigt.quoi = Math.abs(y) > Math.abs(x) * 1.1 ? 'scene' : 'carte'; if (doigt.quoi === 'scene') demande(y < 0 ? 1 : -1); }
    if (doigt.quoi === 'carte') { tire(x - (doigt.px || 0), y - (doigt.py || 0)); doigt.px = x; doigt.py = y; }
  }, { passive: false });
  for (const n of ['touchend', 'touchcancel']) addEventListener(n, () => { doigt = null; }, { passive: true });

  addEventListener('keydown', (e) => {
    if (e.ctrlKey || e.altKey || e.metaKey) return;
    const d = { ArrowDown: 1, PageDown: 1, ArrowRight: 1, ArrowUp: -1, PageUp: -1, ArrowLeft: -1, ' ': e.shiftKey ? -1 : 1, Home: -99, End: 99 }[e.key];
    if (!d) return; e.preventDefault(); if (!e.repeat) demande(d);
  });
}
