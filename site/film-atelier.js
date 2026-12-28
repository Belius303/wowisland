// Firefox rend chaque image du film en mémoire ordinaire, et la passer à la carte graphique bloque la page. On décode donc ici,
// à côté, et la page ne reçoit que des octets prêts à poser.
let dec = null, copies = []; const libres = [];
const copier = async (f) => {
  const n = f.allocationSize(); let b = libres.pop(); if (!b || b.byteLength !== n) b = new ArrayBuffer(n);
  const [l] = await f.copyTo(b), m = { i: Math.round(f.timestamp / 1000), b, pas: l.stride / 4, w: f.codedWidth, h: f.codedHeight, bgr: f.format.startsWith('BGR') }; f.close(); postMessage(m, [b]);
};
onmessage = async ({ data }) => {
  if (data.rendu) { if (libres.length < 10) libres.push(data.rendu); return; }
  try {
    if (!dec || dec.state === 'closed') { dec = new VideoDecoder({ output: (f) => copies.push(copier(f)), error: () => {} }); dec.configure(data.config); }
    for (const [k, [o, t, r]] of data.ech.entries()) dec.decode(new EncodedVideoChunk({ type: k ? 'delta' : 'key', timestamp: r * 1000, data: new Uint8Array(data.brut, o, t) }));
    await dec.flush(); await Promise.all(copies.splice(0)); postMessage({ fin: true });
  } catch (e) { copies = []; postMessage({ fin: true, casse: String(e) }); }
};
