/* ============== Miniaturas generadas desde el modelo 3D ==============
 * Cuando un package no trae miniatura, en vez del dibujo genérico se renderiza la
 * prenda u objeto con su propia malla y textura, en un lienzo invisible, y se guarda
 * en IndexedDB para no volver a calcularla. Solo lectura: no toca la carpeta Mods.
 */
import { D, store, APAR } from "./state.js";
import { makeViewer, parseMeshes, c3get, c3image, isTranslucent, setOfAg, SKINS } from "./viewer3d.js";

const VER = "v4";               // subir si cambia el render, para regenerar todo
const PX = 512;                 // lado del lienzo de render (se recorta después)
const OUT = 256;                // lado de la miniatura final
const mem = new Map();          // clave -> URL del blob, o null si no se pudo
const queue = [], waiting = new Map();
let viewer = null, busy = false, db = null;

/** `key` (opcional): la parte de un color concreto, `TTTTTTTT/GGGGGGGG/IIII…`. */
const keyOf = (it, key) => {
  const pk = store.L?.packages?.[it.p];
  return pk && it.tgi ? `${VER}|${pk.rel}|${key || it.tgi}|${pk.modified}` : null;
};

/* ---------- Caché persistente (IndexedDB) ---------- */
function openDb() {
  if (db) return db;
  db = new Promise(ok => {
    try {
      const r = indexedDB.open("modshelf-miniaturas", 1);
      r.onupgradeneeded = () => r.result.createObjectStore("t");
      r.onsuccess = () => ok(r.result);
      r.onerror = () => ok(null);
    } catch { ok(null); }
  });
  return db;
}
async function dbGet(k) {
  const d = await openDb(); if (!d) return undefined;
  return new Promise(ok => { try { const q = d.transaction("t").objectStore("t").get(k); q.onsuccess = () => ok(q.result); q.onerror = () => ok(undefined); } catch { ok(undefined); } });
}
async function dbPut(k, v) {
  const d = await openDb(); if (!d) return;
  try { d.transaction("t", "readwrite").objectStore("t").put(v, k); } catch { /* sin caché: se recalcula la próxima vez */ }
}

/* ---------- Render ---------- */
function getViewer() {
  if (viewer) return viewer;
  const c = document.createElement("canvas");
  c.setAttribute("aria-hidden", "true");
  Object.assign(c.style, { position: "fixed", left: "-10000px", top: "0", width: PX + "px", height: PX + "px", pointerEvents: "none" });
  document.body.appendChild(c);
  viewer = makeViewer(c);
  if (viewer) { viewer.setScene("light"); viewer.setFloor(false); viewer.setMode("tex"); }
  return viewer;
}
async function render(it, swKey) {
  const v = getViewer(); if (!v) return null;
  const key = swKey || it.tgi.split(":").join("/");
  v.clearParts(); v.setTexture(null); v.setBase([]);
  if (it.kind === "obj" || it.cat === "Objetos") {
    const ms = parseMeshes(await c3get(`/obj/${it.p}/${key}`));
    if (!ms.length) return null;
    const imgs = await Promise.all(ms.map((_, i) => c3image(`/otex${i}/${it.p}/${key}/00000000`).catch(() => null)));
    v.setMeshes([]);
    ms.forEach((m, i) => v.addPart([m], imgs[i], false, false, !!imgs[i] && isTranslucent(imgs[i])));
    v.fit();
  } else {
    let ms = [];
    try { ms = parseMeshes(await c3get(`/mesh/${it.p}/${key}`)); } catch { /* sin malla propia */ }
    if (!ms.length) return onSkin(v, it, key);
    let img = null; try { img = await c3image(`/tex/${it.p}/${key}`); } catch { /* sin textura: queda en arcilla */ }
    v.setMeshes(ms, false);
    v.setTexture(img);
    // Barbas, pestañas y demás de la cara: con la cabeza base, para que no floten.
    if (FACE.has(it.cat)) {
      const info = await c3get(`/swatches/${it.p}/${key}`, "json").catch(() => null);
      const set = info && setOfAg(info.ageGender || 0);
      const head = set ? await c3get(`/base/${set}/head`).then(parseMeshes).catch(() => []) : [];
      if (head.length) { v.setSkinColor(SKINS[1].c); v.setBase(head); }
    }
    if (!img) v.setMode("clay");
  }
  const blob = await v.snapshot();
  v.setMode("tex");
  return blob && crop(blob);
}

/* Maquillaje, iris, rubor, tatuajes y detalles de piel no traen malla: su textura se pinta
 * sobre el cuerpo base del juego (la cara para lo de la cara, el cuerpo para el resto). */
const FACE = new Set(["Maquillaje", "Iris", "Ojos", "Rubor", "Delineador", "Sombra de ojos", "Lápiz labial", "Cejas", "Pestañas", "Base", "Rostro", "Cabeza"]);
async function onSkin(v, it, key) {
  const info = await c3get(`/swatches/${it.p}/${key}`, "json").catch(() => null);
  const set = info && setOfAg(info.ageGender || 0);
  if (!set) return null;
  const img = await c3image(`/tex/${it.p}/${key}`).catch(() => null);
  if (!img) return null;
  const face = FACE.has(it.cat) || it.cat === "Pelo";
  const parts = face ? ["head"] : ["head", "top", "bottom", "shoes"];
  const base = (await Promise.all(parts.map(s => c3get(`/base/${set}/${s}`).then(parseMeshes).catch(() => [])))).flat();
  if (!base.length) return null;
  v.setSkinColor(SKINS[1].c);
  v.setMeshes(base, true);
  v.setTexture(img);
  // De frente (un poco girado) para que se vea la cara o el cuerpo entero.
  v.setCam({ ...v.getCam(), yaw: face ? 0.25 : 0.35, pitch: 0.04 });
  const blob = await v.snapshot();
  return blob && crop(blob);
}

/* Encuadre por lo que se ve: muchas prendas traen partes que la textura vuelve invisibles
 * (mangas, largos alternativos) o piezas sueltas, y la malla entera las encuadra chiquitas.
 * Se mide la zona con píxeles visibles, descartando el 1 % de los bordes (motitas), y se
 * recorta un cuadrado alrededor con un poco de aire. */
async function crop(blob) {
  const bmp = await createImageBitmap(blob);
  const W = bmp.width, H = bmp.height;
  const c = document.createElement("canvas"); c.width = W; c.height = H;
  const g = c.getContext("2d", { willReadFrequently: true });
  g.drawImage(bmp, 0, 0);
  const a = g.getImageData(0, 0, W, H).data;
  const col = new Float64Array(W), row = new Float64Array(H);
  let tot = 0;
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
    const v = a[(y * W + x) * 4 + 3];
    if (v > 24) { col[x] += v; row[y] += v; tot += v; }
  }
  if (!tot) return null;
  const span = arr => {
    const cut = tot * 0.01;
    let lo = 0, hi = arr.length - 1, s = 0;
    while (lo < hi && (s += arr[lo]) <= cut) lo++;
    s = 0;
    while (hi > lo && (s += arr[hi]) <= cut) hi--;
    return [lo, hi];
  };
  const [x0, x1] = span(col), [y0, y1] = span(row);
  const side = Math.min(Math.max(W, H), Math.max(x1 - x0, y1 - y0) * 1.12 + 4);
  const cx = (x0 + x1) / 2, cy = (y0 + y1) / 2;
  const o = document.createElement("canvas"); o.width = OUT; o.height = OUT;
  const og = o.getContext("2d");
  og.imageSmoothingQuality = "high";
  og.drawImage(bmp, cx - side / 2, cy - side / 2, side, side, 0, 0, OUT, OUT);
  bmp.close();
  return new Promise(ok => o.toBlob(ok, "image/png"));
}
/** El mismo ítem en la biblioteca de ahora: su número de archivo cambia al volver a leer Mods. */
function current(it, L) {
  if (L === store.L) return it;
  const rel = L.packages[it.p]?.rel;
  for (const x of D.items.values()) if (x.tgi === it.tgi && store.L.packages[x.p].rel === rel) return x;
  return null;
}
/** Solo se recuerda «no tiene miniatura» si se pudo leer: una falla pasajera se vuelve a probar. */
async function renderAndSave(it, k, sw) {
  const L = store.L;
  try {
    const b = it && await render(it, sw);
    if (it && L === store.L) await dbPut(k, b || "none");
    return b || null;
  } catch { return null; }
}
async function pump() {
  if (busy) return;
  busy = true;
  while (queue.length) {
    const { it: asked, k, sw, L } = queue.shift();
    const it = current(asked, L);
    let url = null;
    try {
      const saved = await dbGet(k);
      if (saved === "none") url = null;
      else if (saved instanceof Blob) url = URL.createObjectURL(saved);
      else {
        const b = await renderAndSave(it, k, sw);
        if (b) url = URL.createObjectURL(b);
      }
    } catch { url = null; }
    mem.set(k, url);
    (waiting.get(k) || []).forEach(el => typeof el === "function" ? el(url) : apply(el, url));
    waiting.delete(k);
    await new Promise(r => setTimeout(r, 0)); // dejar respirar a la interfaz
  }
  busy = false;
}

/* ---------- Conexión con la interfaz ---------- */
function apply(el, url) {
  if (!url || !el.isConnected) return;
  el.innerHTML = `<img src="${url}" alt="" decoding="async" draggable="false">`;
  el.classList.add("done");
}
function want(el) {
  const it = D.items.get(el.dataset.aid);
  const k = it && keyOf(it);
  if (!k) return;
  if (mem.has(k)) { apply(el, mem.get(k)); return; }
  if (waiting.has(k)) { waiting.get(k).push(el); return; }
  waiting.set(k, [el]);
  queue.push({ it, k, L: store.L });
  pump();
}
/** Miniatura de un color de la prenda (para el detalle): la URL, o null si no se pudo. */
const swCache = new Map();
export async function swatchThumb(it, idx) {
  if (it.kind === "obj" || !it.tgi) return null;
  const sk = it.p + "|" + it.tgi;
  let list = swCache.get(sk);
  if (!list) {
    const info = await c3get(`/swatches/${it.p}/${it.tgi.split(":").join("/")}`, "json").catch(() => null);
    list = info?.swatches?.map(s => s.key) || [];
    swCache.set(sk, list);
  }
  const sw = list[idx];
  const k = sw && keyOf(it, sw);
  if (!k) return null;
  if (mem.has(k)) return mem.get(k);
  return new Promise(ok => {
    if (waiting.has(k)) { waiting.get(k).push(ok); return; }
    waiting.set(k, [ok]);
    queue.unshift({ it, k, sw, L: store.L });
    pump();
  });
}

/* ---------- Por adelantado: cuando la app está quieta, de a una y sin apuro ---------- */
let pre = null;
async function preTick() {
  if (APAR.preThumbs === false || document.hidden || queue.length || busy) return;
  if (!pre || pre.lib !== store.L) pre = { lib: store.L, list: [...D.items.values()].filter(i => !i.thumb && i.tgi), i: 0 };
  while (pre.i < pre.list.length) {
    const it = pre.list[pre.i++], k = keyOf(it);
    if (!k || mem.has(k)) continue;
    if ((await dbGet(k)) !== undefined) continue;
    // El visor es uno solo: si se pide otra miniatura mientras tanto, espera su turno
    if (queue.length || busy) { pre.i--; return; }
    busy = true;
    try {
      await renderAndSave(it, k);
    } finally { busy = false; pump(); }
    return;
  }
}
function schedulePre() {
  const run = () => preTick().finally(() => setTimeout(schedulePre, 400));
  if ("requestIdleCallback" in window) requestIdleCallback(run, { timeout: 5000 }); else setTimeout(run, 400);
}

let io = null;
function watch(root) {
  root.querySelectorAll?.(".auto-th:not(.seen)").forEach(el => { el.classList.add("seen"); io.observe(el); });
}
export function startAutoThumbs() {
  io = new IntersectionObserver(es => es.forEach(e => {
    if (!e.isIntersecting) return;
    io.unobserve(e.target);
    want(e.target);
  }), { rootMargin: "200px" });
  watch(document);
  setTimeout(schedulePre, 8000);
  new MutationObserver(ms => ms.forEach(m => m.addedNodes.forEach(n => { if (n.nodeType === 1) { if (n.classList.contains("auto-th")) watch(n.parentNode); else watch(n); } }))).observe(document.body, { childList: true, subtree: true });
}
