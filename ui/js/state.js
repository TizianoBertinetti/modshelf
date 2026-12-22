/* ============================== Estado, utilidades y helpers compartidos ============================== */
import { createHistory, pendingTop } from "./history.js";

export const $ = (s, r = document) => r.querySelector(s);
export const $$ = (s, r = document) => [...r.querySelectorAll(s)];

export const MB = 1048576;
export const CAP = 500 * MB;
export const TAURI = window.__TAURI__;
export const C3 = "http://cas3d.localhost";
export const SEGC = [
  "oklch(0.555 0.168 29)",
  "oklch(0.415 0.085 254)",
  "oklch(0.475 0.092 152)",
  "oklch(0.545 0.122 72)",
  "oklch(0.455 0.095 296)",
  "oklch(0.515 0.132 3)",
  "oklch(0.495 0.068 202)",
  "oklch(0.485 0.065 55)",
];

export const COLORS = {
  SolidBlue: "#3E6FD8", Salmon: "#F08A72", White: "#E8E8E8", Black: "#2A2A2E",
  Red: "#C8313E", Mint: "#7FD1B0", Lilac: "#B59AE0", Beige: "#D8C3A0",
  Pink: "#EFA3C2", Green: "#3F9B5A", Mustard: "#D9A93A", Navy: "#2B3A67",
  Brown: "#7A5236", Grey: "#8C939E",
};
export const CNAMES = Object.keys(COLORS);
export const AGES = ["Niño", "Adolescente", "Joven adulto", "Adulto", "Anciano"];
export const TYPE_NAMES = {
  CASP: "partes de CAS", OBJD: "objetos", COBJ: "catálogo de objetos",
  CLIP: "animaciones", CLHD: "cabeceras de animación", SNR: "sonidos",
  STBL: "textos", DATA: "datos de tuning", XML: "tuning",
};
export const CAT_KIND = {
  "Pelo": "hair", "Partes de arriba": "top", "Partes de abajo": "bottom",
  "Cuerpo entero": "body", "Calzado": "shoes", "Sombreros": "acc",
  "Accesorios": "acc", "Aros": "acc", "Anteojos": "acc", "Collares": "acc",
  "Guantes": "acc", "Pulseras": "acc", "Anillos": "acc", "Piercings": "acc",
  "Medias": "bottom", "Lápiz labial": "makeup", "Sombra de ojos": "makeup",
  "Delineador": "makeup", "Rubor": "makeup", "Base": "makeup",
  "Maquillaje": "makeup", "Cejas": "makeup", "Pestañas": "makeup",
  "Iris": "makeup", "Ojos": "makeup", "Tatuajes": "makeup",
  "Rostro": "makeup", "Objetos": "chair",
};

export const fmt = b => (b >= 1073741824 ? (b / 1073741824).toFixed(1) + " GB" : b >= MB ? (b / MB).toFixed(1) + " MB" : Math.max(1, Math.round(b / 1024)) + " KB").replace(".", ",");
export const esc = s => String(s).replace(/[&<>"]/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));
export const midTrim = (s, max) => s.length <= max ? s : s.slice(0, Math.ceil(max * 0.45)) + "…" + s.slice(-Math.floor(max * 0.5));
export const plural = (n, a, b) => `${n} ${n === 1 ? a : b}`;
export const meterClass = b => b > CAP ? "over" : b > CAP * 0.9 ? "hi" : "";
export const debounce = (fn, ms) => { let t; return (...a) => { clearTimeout(t); t = setTimeout(() => fn(...a), ms); }; };
export const baseName = rel => rel.split("\\").pop();
export const dirOf = rel => { const p = rel.split("\\"); p.pop(); return ["Mods", ...p].join("/"); };
export const isoDate = s => s ? new Date(s * 1000).toISOString().slice(0, 10) : "—";
export const thumbUrl = t => `http://thumb.localhost/${t}`;
export const trayUrl = n => `http://tray.localhost/${encodeURIComponent(n)}`;
export const trayMask = n => `class="trm" style="-webkit-mask-image:url('${trayUrl(n)}?alpha');mask-image:url('${trayUrl(n)}?alpha')"`;
export const touched = r => [...new Set([...(r.moved || []).map(x => x[0]), ...(r.created || []), ...(r.rel ? [r.rel] : [])])];

export function hash(str) {
  let h = 2166136261;
  for (const c of str) { h ^= c.charCodeAt(0); h = Math.imul(h, 16777619); }
  return h >>> 0;
}

// La descripción llega en HTML: se convierte a texto sin insertarla en la página.
export function htmlText(html) {
  const d = new DOMParser().parseFromString(String(html).replace(/<br\s*\/?>/gi, "\n").replace(/<\/(p|div|li|h[1-6]|tr)>/gi, "\n"), "text/html");
  return (d.body.textContent || "").replace(/\n{3,}/g, "\n\n").trim();
}

export const D = { merges: new Map(), items: new Map(), files: new Map(), root: null, conflicts: [] };
export const store = { L: null, TR: null, IN: null, WZ: null, RS_BUSY: false, trLoading: false };
export const TRUSE = new Map();
export const TS = { q: "", sort: "name", open: null };
export const TU = { cats: new Set(), seenCats: new Set(), creator: "", excluded: new Set(), page: 0, busy: false, opening: false };
export const CT = { tab: 2, q: "", cls: "", cat: "", onlyDl: false, mods: [], total: 0, index: 0, loading: false, error: "", cats: null, key: null, dl: null, busy: {}, seq: 0, poll: null };
export const V = { list: [], cols: 1, rowH: 200, rows: 0, gap: 12, head: 30 };

export const APAR_KEY = "modshelf-apariencia";
export const APAR_DEFAULT = { theme: "light", accent: "shu", textScale: 100, density: "comfortable", thumbSize: "md", titleFont: "century", reduceMotion: false, ui: "simple", libBy: "type", startView: "home", notifyDl: true, preThumbs: true, lang: "es", updateCheck: true };
export const THUMB_SIZES = { sm: 120, md: 150, lg: 210 };
export const isSimple = () => APAR.ui !== "advanced";
export const ACCENTS = [
  { id: "shu", name: "Terracota", desc: "Cálido, el de siempre", light: "oklch(0.550 0.150 35)", onLight: "oklch(0.990 0.005 60)", dark: "oklch(0.640 0.150 38)", onDark: "oklch(0.170 0.012 40)" },
  { id: "ai", name: "Índigo", desc: "Índigo clásico", light: "oklch(0.415 0.085 254)", onLight: "oklch(0.975 0.006 254)", dark: "oklch(0.720 0.068 253)", onDark: "oklch(0.205 0.032 254)" },
  { id: "tokiwa", name: "Verde tokiwa", desc: "Pino perenne", light: "oklch(0.475 0.092 152)", onLight: "oklch(0.980 0.008 150)", dark: "oklch(0.515 0.095 152)", onDark: "oklch(0.980 0.008 150)" },
  { id: "yamabuki", name: "Ámbar yamabuki", desc: "Ocre cálido", light: "oklch(0.545 0.122 72)", onLight: "oklch(0.985 0.010 85)", dark: "oklch(0.745 0.132 78)", onDark: "oklch(0.200 0.025 76)" },
  { id: "fuji", name: "Violeta fuji", desc: "Glicina", light: "oklch(0.455 0.095 296)", onLight: "oklch(0.980 0.006 296)", dark: "oklch(0.695 0.092 296)", onDark: "oklch(0.195 0.032 296)" },
  { id: "sakura", name: "Rosa sakura", desc: "Cerezo sobrio", light: "oklch(0.515 0.132 3)", onLight: "oklch(0.980 0.008 3)", dark: "oklch(0.700 0.102 3)", onDark: "oklch(0.205 0.032 3)" },
];
export const APAR = { ...APAR_DEFAULT, ...(window.__APAR_INIT || {}) };

export const S = {
  view: APAR.startView || "home", gameOpen: false, cacheDirty: false, cacheSize: 0, update: null,
  libBy: APAR.libBy === "folder" ? "folder" : "type",
  loc: APAR.libBy === "folder" ? { type: "folder", path: "Mods" } : { type: "cat", cat: "*cas" }, sel: new Set(), anchor: null, active: null,
  f: { q: "", cat: "", creator: "", age: "", seg: null, conf: false, tray: "", weight: "" },
  segBy: "creator", mode: "grid", zoom: THUMB_SIZES[APAR.thumbSize] || 150,
  showInsp: true, treeQ: "", onlyMerges: false, conf: null, drag: null, checking: null, det: null,
};

// Registro de callbacks entre módulos para evitar imports circulares.
export const hooks = {};

const sysThemeMQ = window.matchMedia ? window.matchMedia("(prefers-color-scheme: dark)") : null;
export function resolveTheme(mode = APAR.theme) {
  return mode === "system" ? (sysThemeMQ && sysThemeMQ.matches ? "dark" : "light") : (mode === "dark" ? "dark" : "light");
}
export function applyAppearance(relayout = true) {
  const d = document.documentElement, resolved = resolveTheme(APAR.theme);
  const compact = APAR.density === "compact", scale = (APAR.textScale || 100) / 100;
  d.dataset.theme = resolved;
  d.dataset.accent = APAR.accent;
  d.dataset.density = APAR.density;
  d.dataset.titleFont = APAR.titleFont;
  d.dataset.reduceMotion = APAR.reduceMotion ? "1" : "0";
  d.dataset.ui = APAR.ui === "advanced" ? "advanced" : "simple";
  d.style.setProperty("--text-scale", String(scale));
  d.style.setProperty("--list-row-h", Math.round((compact ? 38 : 46) * Math.max(1, scale * 0.92)) + "px");
  if (relayout && S.view === "explorer" && $("#scroll")) {
    hooks.layout?.();
    hooks.drawVisible?.();
  }
}
export function saveAppearance() {
  try {
    localStorage.setItem(APAR_KEY, JSON.stringify(APAR));
    localStorage.setItem("modshelf-theme", resolveTheme(APAR.theme));
  } catch {}
}
export function wireSystemThemeListener() {
  if (!sysThemeMQ) return;
  const onSysChange = () => {
    if (APAR.theme === "system") {
      applyAppearance(false);
      try { localStorage.setItem("modshelf-theme", resolveTheme("system")); } catch {}
      hooks.syncSettingsAppearanceUI?.();
    }
  };
  if (sysThemeMQ.addEventListener) sysThemeMQ.addEventListener("change", onSysChange);
  else if (sysThemeMQ.addListener) sysThemeMQ.addListener(onSysChange);
}

/* ------------------------------ Datos de biblioteca ------------------------------ */
export const itemsOf = m => D.merges.get(m).items.map(id => D.items.get(id));
export const mergeSize = m => D.merges.get(m).size || 0;
export const inMerge = id => { const it = D.items.get(id); return !!it && !!D.merges.get(it.merge)?.items.includes(id); };
export const pkgName = p => baseName(store.L.packages[p].rel);
export const fileCount = () => D.files.size + D.merges.size;
export const allFolders = (node = D.root, out = []) => { out.push(node); node.children.forEach(c => c.type === "folder" && allFolders(c, out)); return out; };
export const folderCount = () => allFolders().length - 1;
export const modsTotal = () => [...D.merges.keys()].reduce((a, m) => a + mergeSize(m), 0) + [...D.files.values()].reduce((a, f) => a + f.size, 0);
export const folderBytes = node => node.children.reduce((a, c) => a + (c.type === "folder" ? folderBytes(c) : c.type === "merge" ? mergeSize(c.id) : D.files.get(c.id)?.size || 0), 0);

export function findFolder(path, node = D.root) {
  if (!node) return null;
  if (node.path.join("/") === path) return node;
  for (const c of node.children) if (c.type === "folder") { const r = findFolder(path, c); if (r) return r; }
  return null;
}
export function nodeName(c) {
  return c.type === "folder" ? c.name : c.type === "merge" ? D.merges.get(c.id).name : D.files.get(c.id).name;
}

let HEX2 = null;
export function unpackItems(c) {
  if (Array.isArray(c)) return c;
  const H2 = HEX2 || (HEX2 = Array.from({ length: 256 }, (_, i) => i.toString(16).toUpperCase().padStart(2, "0")));
  const hex = n => "#" + H2[n >> 16] + H2[(n >> 8) & 255] + H2[n & 255];
  const conf = new Set(c.conflicts), out = new Array(c.p.length);
  for (let i = 0; i < c.p.length; i++) {
    const name = c.name[i], obj = c.obj[i], inst = c.keyInst[i], tt = c.thumbTg[i];
    out[i] = {
      p: c.p[i], kind: obj ? "obj" : "cas", name,
      title: c.title[i] || (obj ? "Objeto " + name : name),
      creator: c.creators[c.creator[i]], cat: c.cats[c.cat[i]],
      gender: c.genders[c.gender[i]], ages: c.ageSets[c.ages[i]],
      sw: c.sw[i], colors: c.colors[i].map(hex), size: c.size[i],
      res: c.res[i], shared: c.shared[i],
      thumb: tt < 0 ? null : c.thumbTgs[tt] + "/" + (c.thumbInst[i] || inst),
      key: inst ? c.keyTgs[c.keyTg[i]] + ":" + inst : "", conflict: conf.has(i),
    };
  }
  return out;
}

export function linkTray() {
  TRUSE.clear();
  const c = $("#cTray");
  if (c) c.textContent = store.TR ? store.TR.entries.length : "";
  if (!store.TR) return;
  const by = new Map();
  D.items.forEach(i => { const m = D.merges.get(i.merge); if (m) by.set(m.rel + "|" + i.tgi, i.id); });
  store.TR.entries.forEach((e, k) => {
    e.ids = [...new Set(e.items.map(([r, t]) => by.get(r + "|" + t)).filter(Boolean))];
    e.ids.forEach(id => { if (!TRUSE.has(id)) TRUSE.set(id, []); TRUSE.get(id).push(k); });
  });
}

export function buildFromLibrary(lib) {
  lib.items = unpackItems(lib.items);
  store.L = lib;
  D.merges.clear(); D.items.clear(); D.files.clear();
  D.root = { type: "folder", name: "Mods", path: ["Mods"], children: [], open: true };
  const folderFor = path => {
    let node = D.root;
    const parts = path.split("/");
    for (let i = 1; i < parts.length; i++) {
      let n = node.children.find(c => c.type === "folder" && c.name === parts[i]);
      if (!n) { n = { type: "folder", name: parts[i], path: parts.slice(0, i + 1), children: [], open: false }; node.children.push(n); }
      node = n;
    }
    return node;
  };
  const byPkg = lib.packages.map(() => []);
  lib.items.forEach((x, i) => {
    const id = "i" + i, p = lib.packages[x.p];
    D.items.set(id, {
      id, merge: "m" + x.p, p: x.p, kind: CAT_KIND[x.cat] || "top", cat: x.cat,
      creator: x.creator || "Sin identificar", name: x.name, short: x.title,
      colors: x.colors.length ? x.colors : ["#64748B"], sw: x.sw, size: x.size,
      res: x.res, shared: x.shared, date: isoDate(p.modified), ages: x.ages,
      gender: x.gender, conflict: x.conflict, tgi: x.key, thumb: x.thumb,
    });
    byPkg[x.p].push(id);
  });
  lib.packages.forEach((p, i) => {
    const folder = dirOf(p.rel), node = folderFor(folder);
    if (byPkg[i].length) {
      const id = "m" + i;
      D.merges.set(id, { id, name: baseName(p.rel), rel: p.rel, folder, items: byPkg[i], kinds: [], size: p.size, p: i, merged: /^merged/i.test(baseName(p.rel)), loose: p.loose, resources: p.resources, error: p.error, modified: p.modified });
      node.children.push({ type: "merge", id });
    } else {
      const id = "f" + i;
      D.files.set(id, { id, name: baseName(p.rel), rel: p.rel, size: p.size, type: "package", folder, error: p.error, resources: p.resources, partial: !!p.partial });
      node.children.push({ type: "file", id });
    }
  });
  lib.scripts.forEach((s, i) => {
    const id = "s" + i, folder = dirOf(s.rel);
    D.files.set(id, { id, name: baseName(s.rel), rel: s.rel, size: s.size, type: "ts4script", folder, depth: s.depth });
    folderFor(folder).children.push({ type: "file", id });
  });
  const sortNode = n => {
    n.children.sort((a, b) => (a.type === "folder" ? 0 : 1) - (b.type === "folder" ? 0 : 1) || nodeName(a).localeCompare(nodeName(b), "es", { numeric: true }));
    n.children.forEach(c => c.type === "folder" && sortNode(c));
  };
  sortNode(D.root);
  D.conflicts = lib.conflicts.map((c, i) => ({ id: "c" + i, status: "open", packages: c.packages, keys: c.keys, types: c.types, items: c.items.map(x => "i" + x), sample: c.sample }));
  linkTray();
}

/* ------------------------------ Miniaturas SVG de respaldo ------------------------------ */
export function shade(h, a) {
  const n = parseInt(h.slice(1), 16), c = v => Math.max(0, Math.min(255, v));
  return "#" + ((1 << 24) + (c((n >> 16) + a) << 16) + (c(((n >> 8) & 255) + a) << 8) + c((n & 255) + a)).toString(16).slice(1);
}
export function thumb(kind, c) {
  const d = shade(c, -42), l = shade(c, 34);
  const P = {
    top: `<path d="M30 22l14-8h12l14 8 14 16-10 9-8-6v45H34V41l-8 6-10-9z" fill="${c}" stroke="${d}" stroke-width="2"/><path d="M44 14c2 6 10 6 12 0" fill="none" stroke="${d}" stroke-width="2"/>`,
    mtop: `<path d="M28 20l14-6h16l14 6 14 18-10 8-8-6v46H32V40l-8 6-10-8z" fill="${c}" stroke="${d}" stroke-width="2"/><path d="M50 16v70" stroke="${d}" stroke-width="2"/>`,
    bottom: `<path d="M30 16h40l6 70H56l-6-44-6 44H24z" fill="${c}" stroke="${d}" stroke-width="2"/><path d="M30 24h40" stroke="${l}" stroke-width="4"/>`,
    body: `<path d="M40 12h20l4 16 14 58H22l14-58z" fill="${c}" stroke="${d}" stroke-width="2"/><path d="M40 12l-6-4M60 12l6-4" stroke="${d}" stroke-width="2"/><path d="M36 34h28" stroke="${l}" stroke-width="3"/>`,
    shoes: `<path d="M16 60c0-10 6-16 14-16l10 12c8 4 22 6 34 8 8 2 10 8 10 12H16z" fill="${c}" stroke="${d}" stroke-width="2"/><path d="M16 76h68" stroke="${d}" stroke-width="5"/>`,
    acc: `<circle cx="34" cy="56" r="15" fill="none" stroke="${c}" stroke-width="7"/><circle cx="66" cy="56" r="15" fill="none" stroke="${c}" stroke-width="7"/><path d="M34 26v15M66 26v15" stroke="${d}" stroke-width="2"/>`,
    hair: `<path d="M50 14c20 0 30 16 30 34 0 18-4 34-10 38-2-14-4-26-6-34-6 6-22 6-28 0-2 8-4 20-6 34-6-4-10-20-10-38 0-18 10-34 30-34z" fill="${c}" stroke="${d}" stroke-width="2"/><ellipse cx="50" cy="44" rx="15" ry="18" fill="#E9C9AE"/>`,
    makeup: `<rect x="38" y="48" width="24" height="38" rx="3" fill="#2b2b33"/><rect x="40" y="34" width="20" height="16" fill="#c9c9cf"/><path d="M41 34V22l18-8v20z" fill="${c}" stroke="${d}" stroke-width="2"/>`,
    chair: `<path d="M32 14h36v40H32z" fill="${c}" stroke="${d}" stroke-width="2"/><path d="M26 52h48v10H26z" fill="${l}" stroke="${d}" stroke-width="2"/><path d="M30 62v24M70 62v24" stroke="${d}" stroke-width="4"/>`,
    sofa: `<rect x="14" y="34" width="72" height="30" rx="8" fill="${c}" stroke="${d}" stroke-width="2"/><rect x="8" y="44" width="14" height="26" rx="5" fill="${l}" stroke="${d}" stroke-width="2"/><rect x="78" y="44" width="14" height="26" rx="5" fill="${l}" stroke="${d}" stroke-width="2"/><path d="M20 70v12M80 70v12" stroke="${d}" stroke-width="4"/>`,
    lamp: `<path d="M34 16h32l8 26H26z" fill="${c}" stroke="${d}" stroke-width="2"/><path d="M50 42v40" stroke="${d}" stroke-width="3"/><ellipse cx="50" cy="84" rx="16" ry="4" fill="${d}"/>`,
    plant: `<path d="M34 62h32l-4 24H38z" fill="#b5835a" stroke="#7a5236" stroke-width="2"/><path d="M50 62C40 40 22 40 20 30c14-2 26 8 30 32M50 62c4-24 14-40 30-40-2 16-16 24-30 40M50 62V22" fill="${c}" stroke="${d}" stroke-width="2"/>`,
    pose: `<circle cx="38" cy="24" r="8" fill="${c}"/><circle cx="64" cy="26" r="8" fill="${l}"/><path d="M38 32v26l-8 26M38 58l8 26M38 40l-12 10M38 40l16 6M64 34v24l-6 26M64 58l8 26M64 42l-10 4M64 42l12 10" stroke="${d}" stroke-width="4" stroke-linecap="round" fill="none"/>`,
  };
  return `<svg viewBox="0 0 100 100" aria-hidden="true">${P[kind] || P.top}</svg>`;
}
export function itemThumb(i) {
  // Sin miniatura propia: dibujo genérico mientras autothumb.js renderiza el modelo 3D.
  if (!i.thumb) return i.tgi ? `<span class="auto-th" data-aid="${i.id}">${thumb(i.kind, i.colors[0])}</span>` : thumb(i.kind, i.colors[0]);
  const u = thumbUrl(`${i.p}/${i.thumb}`);
  return `<img src="${u}" alt="" loading="lazy" decoding="async" class="masked" data-fk="${i.kind}" data-fc="${i.colors[0]}" style="-webkit-mask-image:url('${u}?alpha');mask-image:url('${u}?alpha')">`;
}
export function wireThumbFallback() {
  document.addEventListener("error", e => {
    const t = e.target;
    if (t.tagName === "IMG" && t.dataset.fk) t.outerHTML = thumb(t.dataset.fk, t.dataset.fc);
  }, true);
}
export function reveal(rel) {
  if (!TAURI) return;
  TAURI.core.invoke("reveal", { rel }).catch(e => toast("No se pudo abrir el Explorador: " + e));
}

/* ------------------------------ Deshacer, toasts y guardas ------------------------------ */
export const history = createHistory({
  invoke: (cmd, args) => TAURI.core.invoke(cmd, args),
  blocked: () => blocked(),
  toast: msg => toast(msg),
  showLibrary: lib => { S.cacheDirty = true; hooks.showLibrary?.(lib); },
  onChange: () => { hooks.refreshChrome?.(); if (S.view === "hist") hooks.renderView?.(); },
  confirm: (entry, check) => hooks.confirmUndo?.(entry, check),
});
export const recorded = () => history.recorded();
export const undo = () => history.undo();
export function toast(msg, opts = {}) {
  const el = document.createElement("div");
  el.className = "toast";
  const span = document.createElement("span");
  span.textContent = msg;
  el.appendChild(span);
  if (opts.action) {
    const b = document.createElement("button");
    b.className = "btn sm";
    b.textContent = opts.action.label;
    b.onclick = () => { el.remove(); opts.action.fn(); };
    el.appendChild(b);
  }
  if (opts.undo) {
    const entry = pendingTop(history.entries);
    const b = document.createElement("button");
    b.className = "btn sm";
    b.textContent = "Deshacer";
    b.onclick = () => {
      if (pendingTop(history.entries)?.id !== entry?.id) { toast("Hiciste otros cambios después: deshacelos en orden con Ctrl+Z."); return; }
      if (S.gameOpen) { blocked(); return; }
      el.remove();
      undo();
    };
    el.appendChild(b);
  }
  const box = $("#toasts");
  box.appendChild(el);
  while (box.children.length > 3) box.firstElementChild.remove();
  setTimeout(() => el.remove(), opts.undo || opts.action ? 8000 : 4000);
}
export function blocked() {
  if (S.gameOpen) { toast("Cerrá Los Sims 4 para hacer cambios en tus mods."); return true; }
  if (S.checking) { toast("Esperá unos segundos: Modshelf está revisando si algo cambió en Mods."); return true; }
  return false;
}
export function applyGuards(root = document) {
  $$("[data-write]", root).forEach(b => {
    if (!("origTitle" in b.dataset)) b.dataset.origTitle = b.title || "";
    b.disabled = S.gameOpen || !!S.checking || b.dataset.off === "1";
    b.title = S.gameOpen ? "Cerrá Los Sims 4 para hacer cambios" : S.checking ? "Esperá a que termine la revisión de Mods" : b.dataset.origTitle;
  });
}
export function changed() { S.cacheDirty = true; }
