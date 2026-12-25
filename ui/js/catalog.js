/* ============================== Descubrir mods (CurseForge + Descargas) ============================== */
import { $, $$, TAURI, S, CT, APAR, hooks, fmt, esc, htmlText, debounce, toast, thumbUrl } from "./state.js";
import { openModal, closeModal } from "./modals.js";
import { startInstallReal } from "./install.js";

const CT_TABS = [["Tendencias", 2, "Lo más popular ahora"], ["Novedades", 11, "Recién publicados"], ["Actualizados", 3, "Con versión nueva"], ["Más descargados", 6, "De todos los tiempos"], ["Destacados", 1, "Elegidos por CurseForge"]];
const CT_SITES = [
  ["The Sims Resource", "https://www.thesimsresource.com/", "El catálogo de CC más grande: ropa, pelo, muebles y Sims."],
  ["Mod The Sims", "https://modthesims.info/", "Mods de juego, correcciones y CC clásico."],
  ["CurseForge", "https://www.curseforge.com/sims4", "La web del catálogo de esta pantalla, con todo su detalle."],
  ["SimsFinds", "https://www.simsfinds.com/", "Buscador de CC con filtros por tipo y creador."],
  ["Patreon", "https://www.patreon.com/", "Donde publican muchos creadores; algunos con acceso anticipado."],
];
const ctNum = n => new Intl.NumberFormat("es", { notation: "compact", maximumFractionDigits: 1 }).format(n || 0);
const ctAgo = d => {
  const t = Date.parse(d); if (!t) return "";
  const days = Math.floor((Date.now() - t) / 864e5);
  return days < 1 ? "hoy" : days < 2 ? "ayer" : days < 31 ? `hace ${days} días` : days < 365 ? `hace ${Math.round(days / 30.4)} meses` : `hace ${Math.round(days / 365)} años`;
};
const ctHidden = () => { try { return new Set(JSON.parse(localStorage.getItem("modshelf-dl-hidden") || "[]")); } catch { return new Set(); } };
function ctHide(paths) {
  const h = ctHidden(); paths.forEach(p => h.add(p));
  try { localStorage.setItem("modshelf-dl-hidden", JSON.stringify([...h].slice(-500))); } catch {}
}
function openSite(url) { TAURI.core.invoke("open_url", { url }).catch(e => toast(String(e))); }

async function ctInit() {
  if (CT.key === null) { try { const s = await TAURI.core.invoke("get_settings"); CT.key = s.curseforge; CT.own = s.curseforgeOwn; } catch { CT.key = false; } if (S.view === "catalog") ctMain(); }
  if (CT.key && !CT.cats) TAURI.core.invoke("cf_categories").then(c => { CT.cats = c; if (S.view === "catalog") ctFilters(); }).catch(e => { CT.cats = []; CT.error = String(e); if (S.view === "catalog") ctResults(); });
  if (CT.key && !CT.mods.length && !CT.loading && !CT.error) ctSearch(false);
  ctDownloads();
}
export async function ctDownloads() {
  if (!TAURI) return;
  try { CT.dl = await TAURI.core.invoke("recent_downloads", { days: 14 }); } catch { CT.dl = []; }
  const fresh = CT.dl.filter(d => !d.installed && !ctHidden().has(d.path));
  const c = $("#cDl"); if (c) c.textContent = fresh.length || "";
  if (S.view === "catalog") ctDlPanel();
  dlNotify(fresh);
}

/* Aviso de descargas nuevas: la primera vez solo recuerda lo que hay; después avisa lo nuevo. */
const DL_SEEN = "modshelf-dl-vistos";
function dlNotify(fresh) {
  let seen;
  try { seen = JSON.parse(localStorage.getItem(DL_SEEN) || "null"); } catch { seen = null; }
  const first = !Array.isArray(seen);
  const known = new Set(first ? [] : seen);
  const nuevos = fresh.filter(d => !known.has(d.path));
  fresh.forEach(d => known.add(d.path));
  try { localStorage.setItem(DL_SEEN, JSON.stringify([...known].slice(-500))); } catch {}
  if (first || !nuevos.length || !APAR.notifyDl || S.view === "catalog") return;
  const msg = nuevos.length === 1 ? `Bajaste un mod nuevo: ${nuevos[0].name}` : `Bajaste ${nuevos.length} mods nuevos`;
  toast(msg, { action: { label: "Ver e instalar", fn: () => hooks.go?.("catalog") } });
}
/** Revisa la carpeta Descargas cada tanto, aunque no estés en esa pantalla. */
export function startDlWatch() {
  if (!TAURI || CT.watch) return;
  ctDownloads();
  CT.watch = setInterval(() => { if (!document.hidden && S.view !== "catalog") ctDownloads(); }, 30000);
}
function ctPoll() {
  clearInterval(CT.poll);
  CT.poll = setInterval(() => {
    if (S.view !== "catalog") { clearInterval(CT.poll); CT.poll = null; return; }
    if (!document.hidden) ctDownloads();
  }, 5000);
}
async function ctSearch(more) {
  if (!CT.key) return;
  const seq = ++CT.seq; CT.loading = true; CT.error = "";
  if (!more) { CT.mods = []; CT.index = 0; }
  ctResults();
  try {
    const r = await TAURI.core.invoke("cf_search", { query: { text: CT.q, classId: CT.cls ? +CT.cls : null, categoryId: CT.cat ? +CT.cat : null, sort: CT.tab, index: more ? CT.index + 40 : 0 } });
    if (seq !== CT.seq) return;
    CT.mods = more ? CT.mods.concat(r.mods) : r.mods; CT.total = r.total; CT.index = r.index;
  } catch (e) { if (seq !== CT.seq) return; CT.error = String(e); if (more) toast("No se pudieron cargar más: " + e); }
  CT.loading = false;
  if (S.view === "catalog") ctResults();
}
export function renderCatalog() {
  const v = $("#view");
  if (!TAURI) { v.innerHTML = `<div class="page"><h1>Descargas</h1><div class="empty"><h3>Disponible en la app instalada</h3></div></div>`; return; }
  v.innerHTML = `<div class="page"><h1>Descargas</h1><p class="sub">Lo que bajes de cualquier sitio y llegue a tu carpeta Descargas aparece acá, listo para instalar.</p>
    <div id="ctDl"></div><div id="ctMain"></div><div id="ctGame"></div>
    <h2 class="ct-h2">Otros sitios</h2><p class="muted" style="font-size:.94rem;margin-bottom:10px">Se abren en tu navegador. Lo que bajes aparece arriba, en “En tu carpeta Descargas”.</p>
    <div class="ct-side">${CT_SITES.map(([n, u, d]) => `<button class="site" data-site="${esc(u)}"><b>${esc(n)}</b><span>${esc(d)}</span></button>`).join("")}</div></div>`;
  $$("[data-site]", v).forEach(b => b.onclick = () => openSite(b.dataset.site));
  ctMain(); ctDlPanel(); ctInit(); ctPoll(); gcRender();
}
function ctMain() {
  const el = $("#ctMain"); if (!el) return;
  if (CT.key === null) { el.innerHTML = ""; return; }
  if (!CT.key) {
    el.innerHTML = `<section class="cf-wait"><div class="cf-wait-h"><span class="tag amber">En revisión</span><h2>El catálogo de CurseForge llega pronto</h2></div>
    <p>Pedimos a CurseForge permiso para mostrar su catálogo acá adentro. Cuando lo aprueben vas a poder buscar ropa, pelo, muebles y mods, y instalarlos con un clic. Mientras tanto, lo que bajes desde la web aparece arriba, en tu carpeta Descargas.</p>
    <ol class="cf-steps"><li class="done">Solicitud enviada</li><li class="now">CurseForge la está revisando</li><li>Catálogo dentro de Modshelf</li></ol></section>
    <details class="adv cf-own"><summary>Tengo mi propia clave de CurseForge</summary><div class="panel" style="padding:18px;margin-top:10px"><h3 style="font-size:1.15rem">Conectar con CurseForge</h3>
    <p class="muted" style="font-size:.94rem;line-height:1.55;margin-top:6px;max-width:640px">CurseForge pide una clave gratuita para que otras apps lean su catálogo. Pedila en la consola de CurseForge para desarrolladores (con tu cuenta de CurseForge), copiala y pegala acá. Queda guardada solo en esta computadora.</p>
    <div style="display:flex;gap:8px;margin-top:12px;flex-wrap:wrap;max-width:640px"><input class="input" id="cfKey" type="password" autocomplete="off" spellcheck="false" placeholder="Clave de la API de CurseForge" style="flex:1;min-width:240px"><button class="btn primary" id="cfSave">Conectar</button><button class="btn" id="cfGet">Pedir una clave</button></div>
    <div id="cfErr" class="depth-bad" style="font-size:.9rem;margin-top:8px"></div></div></details>`;
    $("#cfGet").onclick = () => openSite("https://console.curseforge.com/");
    const save = async () => {
      const b = $("#cfSave"), key = $("#cfKey").value; if (!key.trim()) return;
      b.disabled = true; b.textContent = "Comprobando…";
      try { await TAURI.core.invoke("cf_set_key", { key }); CT.key = true; CT.own = true; CT.cats = null; CT.error = ""; toast("Conectado con CurseForge"); ctMain(); ctInit(); }
      catch (e) { $("#cfErr").textContent = String(e); b.disabled = false; b.textContent = "Conectar"; }
    };
    $("#cfSave").onclick = save;
    $("#cfKey").onkeydown = e => { if (e.key === "Enter") save(); };
    return;
  }
  el.innerHTML = `<div class="ct-tabs" role="tablist">${CT_TABS.map(([n, id, t]) => `<button role="tab" title="${esc(t)}" aria-selected="${CT.tab === id}" class="${CT.tab === id ? "on" : ""}" data-tab="${id}">${n}</button>`).join("")}</div>
    <div class="ct-filters" id="ctFilters"></div><div id="ctRes"></div>`;
  $$("[data-tab]", el).forEach(b => b.onclick = () => {
    CT.tab = +b.dataset.tab;
    $$("[data-tab]", el).forEach(x => { x.classList.toggle("on", x === b); x.setAttribute("aria-selected", x === b); });
    ctSearch(false);
  });
  ctFilters(); ctResults();
}
function ctFilters() {
  const el = $("#ctFilters"); if (!el) return;
  const cats = CT.cats || [], classes = cats.filter(c => c.isClass), sub = cats.filter(c => !c.isClass && (!CT.cls || c.classId == CT.cls || c.parentId == CT.cls));
  el.innerHTML = `<input class="input" id="ctQ" type="search" placeholder="Buscar por nombre o creador" value="${esc(CT.q)}" aria-label="Buscar mods">
    ${classes.length ? `<select class="select" id="ctCls" aria-label="Sección"><option value="">Todas las secciones</option>${classes.map(c => `<option value="${c.id}" ${CT.cls == c.id ? "selected" : ""}>${esc(c.name)}</option>`).join("")}</select>` : ""}
    <select class="select" id="ctCat" aria-label="Categoría" ${CT.cats ? "" : "disabled"}><option value="">${CT.cats ? "Todas las categorías" : "Cargando categorías…"}</option>${sub.map(c => `<option value="${c.id}" ${CT.cat == c.id ? "selected" : ""}>${esc(c.name)}</option>`).join("")}</select>
    <label class="muted" style="font-size:.94rem;display:flex;gap:6px;align-items:center"><input type="checkbox" id="ctOnly" ${CT.onlyDl ? "checked" : ""} style="accent-color:var(--accent)">Solo los que se instalan desde acá</label>
    ${CT.own ? `<button class="btn sm" id="ctKey" style="margin-left:auto" title="Cambiar o quitar tu clave de CurseForge">Clave</button>` : ""}`;
  $("#ctQ").oninput = debounce(() => { CT.q = $("#ctQ").value; ctSearch(false); }, 400);
  if ($("#ctCls")) $("#ctCls").onchange = e => { CT.cls = e.target.value; CT.cat = ""; ctFilters(); ctSearch(false); };
  $("#ctCat").onchange = e => { CT.cat = e.target.value; ctSearch(false); };
  $("#ctOnly").onchange = e => { CT.onlyDl = e.target.checked; ctResults(); };
  if ($("#ctKey")) $("#ctKey").onclick = () => {
    openModal(`<div class="modal-h"><h2>Clave de CurseForge</h2></div><div class="modal-b"><p class="muted" style="font-size:1rem">Está guardada en esta computadora. Si la quitás, Modshelf usa la clave que trae incluida (si la tiene).</p></div><div class="modal-f"><button class="btn" data-close>Cancelar</button><button class="btn danger" id="cfDel">Quitar la clave</button></div>`);
    const d = $("#cfDel");
    if (d) d.onclick = async () => { await TAURI.core.invoke("cf_set_key", { key: "" }).catch(() => {}); closeModal(); CT.key = null; CT.own = false; CT.mods = []; CT.cats = null; CT.error = ""; ctMain(); ctInit(); };
  };
}
function ctCard(m, i) {
  const b = CT.busy[m.id];
  return `<div class="mc"><button class="top" data-open="${i}" aria-label="Ver ${esc(m.name)}">${m.logo ? `<img class="logo" src="${esc(m.logo)}" alt="" loading="lazy" referrerpolicy="no-referrer">` : '<div class="logo"></div>'}
   <div style="min-width:0"><div class="nm">${esc(m.name)}</div><div class="by">${esc(m.authors.join(", ") || "Autor desconocido")}</div></div></button>
   <div class="sum">${esc(m.summary)}</div>
   <div class="meta"><span title="Descargas">${ctNum(m.downloads)} descargas</span><span title="${esc(m.updated)}">${CT.tab === 11 ? "Publicado " : "Actualizado "}${ctAgo(CT.tab === 11 ? m.released || m.created : m.updated)}</span></div>
   <div class="act">${m.canDownload ? `<button class="btn primary sm" data-get="${i}" ${b ? "disabled" : ""}>${b ? "Descargando…" : "Instalar"}</button>` : `<button class="btn sm" data-web="${i}" title="El autor solo permite bajarlo desde su página">Abrir en CurseForge</button>`}</div></div>`;
}
function ctResults() {
  const el = $("#ctRes"); if (!el) return;
  const list = CT.mods.map((m, i) => [m, i]).filter(([m]) => !CT.onlyDl || m.canDownload);
  if (CT.error && !CT.mods.length) {
    el.innerHTML = `<div class="empty" style="padding:40px"><h3>No se pudo cargar el catálogo</h3><p>${esc(CT.error)}</p><div style="display:flex;gap:8px;justify-content:center"><button class="btn" id="ctRetry">Reintentar</button>${!CT.own && CT.error.includes("rechazó") ? `<button class="btn" id="ctOwn">Usar mi propia clave</button>` : ""}</div></div>`;
    $("#ctRetry").onclick = () => { CT.error = ""; ctSearch(false); };
    const ow = $("#ctOwn"); if (ow) ow.onclick = () => { CT.key = false; CT.error = ""; ctMain(); };
    return;
  }
  if (CT.loading && !CT.mods.length) { el.innerHTML = `<div class="empty" style="padding:40px"><h3>Buscando en CurseForge…</h3></div>`; return; }
  if (!list.length) { el.innerHTML = `<div class="empty" style="padding:40px"><h3>No hay mods con esos filtros</h3><p>Probá con otra palabra, otra categoría o sacá “Solo los que se instalan desde acá”.</p></div>`; return; }
  const more = CT.mods.length < Math.min(CT.total, 10000);
  el.innerHTML = `<div class="muted" style="font-size:.9rem;margin-bottom:8px">${CT.total.toLocaleString("es")} mods${CT.onlyDl ? `; ${list.length} de los ${CT.mods.length} cargados se instalan desde acá` : ""}</div>
    <div class="ct-grid">${list.map(([m, i]) => ctCard(m, i)).join("")}</div>
    ${more ? `<div style="text-align:center;margin-top:14px"><button class="btn" id="ctMore" ${CT.loading ? "disabled" : ""}>${CT.loading ? "Cargando…" : "Ver más"}</button></div>` : ""}`;
  $$("[data-open]", el).forEach(b => b.onclick = () => ctDetail(CT.mods[+b.dataset.open]));
  $$("[data-get]", el).forEach(b => b.onclick = () => ctInstall(CT.mods[+b.dataset.get]));
  $$("[data-web]", el).forEach(b => b.onclick = () => openSite(CT.mods[+b.dataset.web].url));
  const mb = $("#ctMore"); if (mb) mb.onclick = () => ctSearch(true);
}
async function ctInstall(m) {
  if (!m.file || CT.busy[m.id]) return;
  CT.busy[m.id] = true; ctResults();
  try {
    const path = await TAURI.core.invoke("cf_download", { modId: m.id, fileId: m.file.id });
    delete CT.busy[m.id]; closeModal(); startInstallReal([path]);
  } catch (e) {
    delete CT.busy[m.id]; if (S.view === "catalog") ctResults();
    toast(String(e)); if (String(e).includes("su página")) openSite(m.url);
  }
}
function ctDetail(m) {
  openModal(`<div class="modal-h" style="display:flex;gap:12px;align-items:center">${m.logo ? `<img src="${esc(m.logo)}" alt="" style="width:48px;height:48px;border-radius:var(--radius-sm);object-fit:cover" referrerpolicy="no-referrer">` : ""}<div><h2>${esc(m.name)}</h2><div class="muted" style="font-size:.94rem">${esc(m.authors.join(", "))}</div></div></div>
    <div class="modal-b"><div style="display:flex;gap:6px;flex-wrap:wrap">${m.categories.map(c => `<span class="tag">${esc(c)}</span>`).join("")}</div>
    <div class="muted" style="font-size:.94rem;margin-top:10px">${ctNum(m.downloads)} descargas · publicado ${ctAgo(m.released || m.created)} · actualizado ${ctAgo(m.updated)}${m.file ? ` · ${esc(m.file.name)} (${fmt(m.file.size)})` : ""}</div>
    ${m.screenshots.length ? `<div class="ct-shots">${m.screenshots.slice(0, 8).map(u => `<img src="${esc(u)}" alt="" loading="lazy" referrerpolicy="no-referrer">`).join("")}</div>` : ""}
    <div class="ct-desc" id="ctDesc">${esc(m.summary)}</div>
    ${m.canDownload ? "" : `<p class="muted" style="font-size:.94rem;margin-top:10px">El autor solo permite bajarlo desde su página. Cuando termine de bajar, aparece en “Bajado a Descargas” para instalarlo.</p>`}</div>
    <div class="modal-f"><button class="btn" data-close>Cerrar</button><div style="display:flex;gap:8px"><button class="btn" id="ctWeb">Abrir en CurseForge</button>${m.canDownload ? `<button class="btn primary" id="ctGet">Instalar</button>` : ""}</div></div>`, { wide: true });
  $("#ctWeb").onclick = () => openSite(m.url);
  const g = $("#ctGet"); if (g) g.onclick = () => { g.disabled = true; g.textContent = "Descargando…"; ctInstall(m); };
  TAURI.core.invoke("cf_description", { modId: m.id }).then(h => { const el = $("#ctDesc"), t = htmlText(h); if (el && t) el.textContent = t; }).catch(() => {});
}
function ctDlPanel() {
  const el = $("#ctDl"); if (!el) return;
  const hid = ctHidden(), list = (CT.dl || []).filter(d => !hid.has(d.path)), fresh = list.filter(d => !d.installed);
  if (!list.length) { el.innerHTML = `<div class="panel empty-dl"><b>Todavía no hay descargas nuevas</b><span class="muted">Cuando bajes un mod (.zip, .rar, .7z o .package), aparece acá solo.</span></div>`; return; }
  el.innerHTML = `<h2 class="ct-h2" style="margin-top:18px">En tu carpeta Descargas</h2><p class="muted" style="font-size:.94rem;margin-bottom:10px">Mods de los últimos 14 días. Antes de copiar nada vas a ver qué trae cada uno y dónde va.</p>
    <div class="panel">${list.slice(0, 12).map((d, i) => `<div class="dl-row"><div class="n"><div class="mono" title="${esc(d.path)}">${esc(d.name)}</div><div class="muted" style="font-size:.88rem">${fmt(d.size)} · ${ctAgo(new Date(d.modified).toISOString())}</div></div>
      ${d.installed ? '<span class="tag green">Ya está en Mods</span>' : d.kind === "script" ? '<span class="tag blue">Mod de juego</span>' : d.kind === "archive" ? '<span class="tag">Comprimido</span>' : '<span class="tag purple">CC</span>'}
      <button class="btn sm ${d.installed ? "" : "primary"}" data-dlin="${i}">${d.installed ? "Actualizar" : "Instalar"}</button><button class="btn sm" data-dlhide="${i}" title="No mostrar más este archivo" aria-label="Ocultar ${esc(d.name)}">Ocultar</button></div>`).join("")}</div>
    ${fresh.length > 1 ? `<div style="margin-top:8px"><button class="btn sm" id="dlAll">Instalar los ${fresh.length} nuevos</button></div>` : ""}`;
  const shown = list.slice(0, 12);
  $$("[data-dlin]", el).forEach(b => b.onclick = () => startInstallReal([shown[+b.dataset.dlin].path]));
  $$("[data-dlhide]", el).forEach(b => b.onclick = () => { ctHide([shown[+b.dataset.dlhide].path]); ctDownloads(); });
  const all = $("#dlAll"); if (all) all.onclick = () => startInstallReal(fresh.map(d => d.path));
}

/* ------------------------------ Vista previa: la ropa del juego ------------------------------ */
// Mientras CurseForge revisa la solicitud, el catálogo se prueba con la ropa que ya trae el juego.
// Solo lectura: nada se copia a Mods.
const GC = { group: "", pack: "", q: "", items: [], total: 0, groups: [], packs: [], loading: false, error: "", seq: 0, pick: {} };
const GC_GROUPS = ["Ropa", "Pelo", "Accesorios", "Maquillaje y piel", "Otros CC"];
const packName = p => p === "Juego base" ? p : `Pack ${p}`;
async function gcLoad(more) {
  const seq = ++GC.seq; GC.loading = true; GC.error = "";
  if (!more) { GC.items = []; GC.pick = {}; }
  gcResults();
  try {
    const r = await TAURI.core.invoke("game_catalog", { group: GC.group, pack: GC.pack, query: GC.q, offset: more ? GC.items.length : 0, limit: 60 });
    if (seq !== GC.seq) return;
    GC.items = more ? GC.items.concat(r.items) : r.items; GC.total = r.total; GC.groups = r.groups; GC.packs = r.packs;
  } catch (e) { if (seq !== GC.seq) return; GC.error = String(e); }
  GC.loading = false;
  if (S.view === "catalog") { gcFilters(); gcResults(); }
}
function gcRender() {
  const el = $("#ctGame"); if (!el) return;
  el.innerHTML = `<h2 class="ct-h2">Vista previa del catálogo</h2>
    <p class="muted gc-sub">Así se va a ver el catálogo. Mientras tanto lo probamos con la ropa que ya trae tu juego: solo se mira, no se copia nada a Mods.</p>
    <div class="ct-filters" id="gcFilters"></div><div id="gcRes"></div>`;
  gcFilters(); gcLoad(false);
}
function gcFilters() {
  const el = $("#gcFilters"); if (!el) return;
  const typing = document.activeElement?.id === "gcQ" ? document.activeElement : null;
  const typed = typing ? typing.value : GC.q, caret = typing?.selectionStart; // puede haber seguido escribiendo
  const n = Object.fromEntries(GC.groups), all = GC.groups.reduce((a, g) => a + g[1], 0);
  const chip = (v, label, c) => `<button class="chip${GC.group === v ? " on" : ""}" data-gcg="${esc(v)}" aria-pressed="${GC.group === v}">${esc(label)}${c ? ` <span class="n">${c.toLocaleString("es")}</span>` : ""}</button>`;
  el.innerHTML = `<div class="chips" role="group" aria-label="Tipo">${chip("", "Todo", all)}${GC_GROUPS.filter(g => n[g]).map(g => chip(g, g, n[g])).join("")}</div>
    <input class="input" id="gcQ" type="search" placeholder="Buscar en la ropa del juego" value="${esc(typed)}" aria-label="Buscar en la ropa del juego">
    <select class="select" id="gcPack" aria-label="Origen"><option value="">Juego base y packs</option>${GC.packs.map(([p, c]) => `<option value="${esc(p)}" ${GC.pack === p ? "selected" : ""}>${esc(packName(p))} (${c.toLocaleString("es")})</option>`).join("")}</select>`;
  $$("[data-gcg]", el).forEach(b => b.onclick = () => { GC.group = b.dataset.gcg; GC.pack = ""; gcLoad(false); });
  const q = $("#gcQ");
  q.oninput = debounce(() => { GC.q = q.value; gcLoad(false); }, 350);
  if (typing) { q.focus(); q.setSelectionRange(caret, caret); }
  $("#gcPack").onchange = e => { GC.pack = e.target.value; gcLoad(false); };
}
// Las miniaturas del juego son JPEG con la transparencia aparte: se recorta con una máscara, como en la Biblioteca.
const gcImg = inst => { const u = thumbUrl("game/" + inst); return `<img loading="lazy" decoding="async" alt="" class="masked" src="${u}" style="-webkit-mask-image:url('${u}?alpha');mask-image:url('${u}?alpha')">`; };
const hex6 = c => "#" + (c & 0xffffff).toString(16).padStart(6, "0");
function gcCard(it, i) {
  const cur = GC.pick[i] || 0, sw = it.swatches[cur] || it.swatches[0];
  const dots = it.swatches.slice(0, 8).map(([, c], k) => `<button class="sw${k === cur ? " on" : ""}" data-gci="${i}" data-gck="${k}" style="background:${hex6(c)}" aria-label="Color ${k + 1} de ${it.swatches.length}" title="Color ${k + 1} de ${it.swatches.length}"></button>`).join("");
  return `<article class="gc-card"><div class="gc-thumb">${gcImg(sw[0])}</div>
    <div class="gc-txt"><b title="${esc(it.title)}">${esc(it.title)}</b><span class="muted">${esc(it.kind)}${it.gender ? ` · ${esc(it.gender)}` : ""} · ${esc(packName(it.pack))}</span><span class="muted adv mono gc-raw">${esc(it.name)}</span>
    <div class="gc-sw">${dots}${it.swatches.length > 8 ? `<span class="muted">+${it.swatches.length - 8}</span>` : ""}</div>
    <div class="gc-foot"><span class="tag green">En tu juego</span><button class="btn sm" disabled title="Las prendas del juego no hace falta instalarlas">Instalar</button></div></div></article>`;
}
function gcResults() {
  const el = $("#gcRes"); if (!el) return;
  if (GC.error) { el.innerHTML = `<div class="panel empty-dl"><b>No se pudo leer la ropa del juego</b><span class="muted">${esc(GC.error)}</span></div>`; return; }
  if (GC.loading && !GC.items.length) { el.innerHTML = `<div class="panel empty-dl"><b>Leyendo la ropa del juego…</b><span class="muted">La primera vez tarda un poco; después abre al instante.</span></div>`; return; }
  if (!GC.items.length) { el.innerHTML = `<div class="panel empty-dl"><b>No hay prendas con esos filtros</b></div>`; return; }
  el.innerHTML = `<div class="gc-grid">${GC.items.map(gcCard).join("")}</div>
    <div class="gc-more"><span class="muted">${GC.items.length.toLocaleString("es")} de ${GC.total.toLocaleString("es")}</span>${GC.items.length < GC.total ? `<button class="btn" id="gcMore" ${GC.loading ? "disabled" : ""}>${GC.loading ? "Cargando…" : "Ver más"}</button>` : ""}</div>`;
  $$("[data-gci]", el).forEach(b => b.onclick = () => {
    const i = +b.dataset.gci, k = +b.dataset.gck; GC.pick[i] = k;
    const card = b.closest(".gc-card");
    card.querySelector(".gc-thumb").innerHTML = gcImg(GC.items[i].swatches[k][0]);
    $$(".sw", card).forEach((x, j) => x.classList.toggle("on", j === k));
  });
  const m = $("#gcMore"); if (m) m.onclick = () => gcLoad(true);
}
