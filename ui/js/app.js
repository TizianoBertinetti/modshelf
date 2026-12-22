/* ============================== Punto de entrada: cromo, navegación, teclado y arranque ============================== */
import { startAutoThumbs } from "./autothumb.js";
import { startI18n } from "./i18n.js";
import { resumeBisect } from "./mods.js";
import { startDlWatch } from "./catalog.js";
import {
  $, $$, TAURI, D, S, store, APAR, V,
  fmt, esc, plural, fileCount, modsTotal, buildFromLibrary,
  applyAppearance, saveAppearance, wireSystemThemeListener, wireThumbFallback,
  applyGuards, toast, undo, hooks, history,
} from "./state.js";
import { pendingTop } from "./history.js";
import {
  closeModal, trapFocus, wireModalBackdrop, openHelp, wireThumbEvents,
  openPalette, closePalette, wirePalette, clearCache, syncSettingsAppearanceUI,
} from "./modals.js";
import { openRemove, openWizard, wirePointerDrag } from "./ops.js";
import {
  openMerge, openFolder, renderExplorer, renderTree, renderLocation, renderTools,
  renderPills, renderList, layout, drawVisible, paintSel, renderInsp, stepActive,
  updateSelbar, wireSelbar, selectedIds, rememberView, restoreView, rememberSel,
  restoreSel, detText, detAsked, setDetLast, wireTreeEvents, wireDetailsEvents,
} from "./explorer.js";
import { renderHome, renderConflicts } from "./home-conflicts.js";
import { renderInstall, wireNativeDrop } from "./install.js";
import { ctDownloads, renderCatalog } from "./catalog.js";
import { loadTray, trayWarn, trayNote, renderTray } from "./tray.js";
import { renderToolsPage, renderHistory, renderSettingsPage, setUIMode, syncUISeg, openOrganize, maybeWelcome, showUpdate, confirmUndo } from "./pages.js";

/* ------------------------------ Cromo y navegación ------------------------------ */
function refreshChrome() {
  const p = $("#gamePill");
  p.className = "pill " + (S.gameOpen ? "danger" : "safe");
  p.innerHTML = `<span class="dot"></span>${S.gameOpen ? "Sims 4 abierto" : "Sims 4 cerrado"}`;
  p.title = "Se comprueba cada pocos segundos";
  const cp = $("#cachePill");
  cp.className = "pill adv" + (S.cacheDirty ? " warn" : "");
  cp.innerHTML = `<span class="dot"></span>Caché ${fmt(S.cacheSize)}`;
  cp.dataset.origTitle = S.cacheDirty ? "Hay cambios: borrá la caché de miniaturas" : "La caché de miniaturas está al día";
  const last = pendingTop(history.entries);
  $("#undoBtn").disabled = !last || history.busy || S.gameOpen;
  $("#undoBtn").title = S.gameOpen ? "Cerrá Los Sims 4 para deshacer" : last ? `Deshacer: ${last.label} (Ctrl+Z)` : "Nada para deshacer";
  $("#cMerges").textContent = D.items.size ? D.items.size.toLocaleString("es") : "";
  $("#cConf").textContent = D.conflicts.filter(c => c.status === "open").length || "";
  $$(".nav").forEach(n => { const on = n.dataset.go === S.view || (S.view === "install" && n.dataset.go === "tools"); n.classList.toggle("on", on); n.setAttribute("aria-current", on ? "page" : "false"); });
  let ib = "";
  if (S.gameOpen) ib += `<div class="infobar danger" role="alert"><span class="dot"></span><b>Los Sims 4 está abierto.</b> Mientras el juego corre no se pueden modificar archivos de Mods: las acciones que escriben están deshabilitadas.</div>`;
  if (store.L && store.L.pending) ib += `<div class="infobar"><span class="dot"></span>Leyendo las prendas y objetos de cada archivo (<span id="detTxt">${detText()}</span>). Ya podés usar la app: los archivos que faltan aparecen sin sus ítems, y los de la carpeta que abras se leen primero.</div>`;
  if (S.checking) ib += `<div class="infobar"><span class="dot"></span>Revisando si algo cambió en Mods desde la última vez (<span id="checkTxt">${S.checking.t ? `${S.checking.d.toLocaleString("es")} de ${S.checking.t.toLocaleString("es")} archivos` : "empezando"}</span>). Ya podés mirar y buscar; los cambios se habilitan al terminar.</div>`;
  if (S.cacheDirty && !S.gameOpen) ib += `<div class="infobar warn"><span class="dot"></span>Cambiaste mods: borrá <span class="mono">localthumbcache.package</span> (${fmt(S.cacheSize)}) para que el juego regenere las miniaturas.<button class="btn sm" data-write id="clearCache">Borrar caché</button></div>`;
  if (S.update) ib += `<div class="infobar"><span class="dot"></span>Hay una versión nueva de Modshelf (${esc(S.update.version)}).<button class="btn sm" id="updSee">Ver</button><button class="btn sm ghost" id="updLater">Ahora no</button></div>`;
  $("#infobars").innerHTML = ib;
  const us = $("#updSee"); if (us) us.onclick = () => showUpdate(S.update);
  const ul = $("#updLater"); if (ul) ul.onclick = () => { S.update = null; refreshChrome(); };
  const cc = $("#clearCache"); if (cc) cc.onclick = clearCache;
  $("#storage").innerHTML = `<div class="row"><span>Carpeta Mods</span><b>${fmt(modsTotal())}</b></div><div class="row muted"><span>${fileCount().toLocaleString("es")} archivos</span><span class="adv">${D.merges.size} merges</span></div>`;
  const sl = $("#statusLeft");
  if (sl) sl.textContent = `${fileCount().toLocaleString("es")} archivos · ${D.merges.size.toLocaleString("es")} con ítems · ${fmt(modsTotal())}`;
  applyGuards();
}

function go(view) { S.view = view; closePalette(); renderView(true); refreshChrome(); }
function refreshAll() { renderView(); refreshChrome(); }
function renderView(full) {
  updateSelbar();
  if (S.view === "explorer" && !full && $("#ex")) { renderTree(); renderLocation(); }
  else ({ home: renderHome, explorer: renderExplorer, conflicts: renderConflicts, install: renderInstall, tray: renderTray, catalog: renderCatalog, tools: renderToolsPage, hist: renderHistory, set: renderSettingsPage })[S.view]();
  applyGuards($("#view"));
}
async function refreshFiles(rels) {
  showLibrary(await TAURI.core.invoke("refresh_files", { rels }));
}
// Muestra una biblioteca que ya devolvió el backend (después de un cambio).
function showLibrary(lib) {
  const view = rememberView(), s = rememberSel();
  buildFromLibrary(lib); restoreView(view);
  S.sel.clear(); S.active = null;
  refreshChrome(); renderView(true);
  const sc = $("#scroll"); if (sc && s && s.scroll) { sc.scrollTop = s.scroll; drawVisible(); }
  if (store.TR && !store.L.pending) loadTray();
}

/* ------------------------------ Registro de hooks ------------------------------ */
Object.assign(hooks, {
  confirmUndo,
  refreshChrome, renderView, refreshAll, refreshFiles, showLibrary, go, openOrganize,
  openMerge, openFolder, layout, drawVisible, syncSettingsAppearanceUI,
  loadTray, openWizard, openHelp, openSettings: () => go("set"), openPalette, clearCache,
  boot, paintSel, renderInsp, renderTools, renderPills, renderList,
  selectedIds, trayWarn, trayNote,
});

/* ------------------------------ Enlaces globales y arranque ------------------------------ */
$$(".nav").forEach(n => n.onclick = () => go(n.dataset.go));
$$(".flow").forEach(b => b.onclick = () => { const f = b.dataset.flow; if (f === "merge") openWizard(); else go(f); });
$("#cachePill").onclick = clearCache;
$("#undoBtn").onclick = undo;
$("#themeBtn").onclick = () => {
  APAR.theme = document.documentElement.dataset.theme === "light" ? "dark" : "light";
  applyAppearance(false); saveAppearance(); syncSettingsAppearanceUI();
};
$("#helpBtn").onclick = openHelp;
$("#setBtn").onclick = () => go("set");
$$("[data-uimode]").forEach(b => b.onclick = () => setUIMode(b.dataset.uimode));
syncUISeg();
$("#cmdTrigger").onclick = openPalette;

addEventListener("keydown", e => {
  if ($("#palBackdrop").classList.contains("show")) {
    if (e.target.id !== "palInput" && (e.key === "Escape" || ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k"))) { e.preventDefault(); closePalette(); }
    return;
  }
  if ($("#backdrop").classList.contains("show")) {
    if (e.key === "Escape") closeModal(); else trapFocus(e, $("#modal"));
    return;
  }
  const mod = e.ctrlKey || e.metaKey, k = e.key.toLowerCase(), typing = ["INPUT", "SELECT", "TEXTAREA"].includes(document.activeElement?.tagName);
  if (mod && k === "k") { e.preventDefault(); openPalette(); return; }
  if (mod && k === "m") { e.preventDefault(); openWizard(); return; }
  if (mod && k === "i") { e.preventDefault(); go("install"); return; }
  if (mod && k === "z" && !typing) { e.preventDefault(); undo(); return; }
  if (e.altKey && !mod && /^[1-7]$/.test(e.key)) { e.preventDefault(); go(["home", "explorer", "conflicts", "tray", "catalog", "tools", "hist"][+e.key - 1]); return; }
  if (mod && k === "f" && S.view === "explorer" && $("#q")) { e.preventDefault(); $("#q").focus(); $("#q").select(); return; }
  if (typing) { if (e.key === "Escape") document.activeElement.blur(); return; }
  if (e.key === "?" && !mod && !e.altKey) { e.preventDefault(); openHelp(); return; }
  if (S.view !== "explorer" || !(S.loc.type === "merge" || S.loc.type === "cat")) return;
  if (mod && k === "a") { e.preventDefault(); S.sel = new Set(V.list.map(i => i.id)); paintSel(); renderInsp(); return; }
  if (e.key === "Delete" && !mod && S.sel.size && S.loc.type === "merge") { e.preventDefault(); openRemove(); return; }
  if (e.key === "Escape") { S.sel.clear(); S.active = null; paintSel(); renderInsp(); return; }
  const inTreeOrCtrl = e.target.closest?.("#tree, button, a, input, select, textarea, .swpick");
  if (!mod && !e.altKey && !inTreeOrCtrl) {
    if (e.key === "ArrowRight" || e.key === "ArrowLeft") {
      e.preventDefault();
      stepActive(e.key === "ArrowRight" ? 1 : -1);
      return;
    }
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const step = S.mode === "list" ? 1 : (V.cols || 1);
      stepActive(e.key === "ArrowDown" ? step : -step);
      return;
    }
    if (e.key === " " && S.active) {
      e.preventDefault();
      if (S.sel.has(S.active)) S.sel.delete(S.active);
      else S.sel.add(S.active);
      S.anchor = S.active;
      paintSel();
      renderInsp();
      return;
    }
    if (e.key === "Enter" && S.active) {
      const btn3d = $("#open3d");
      if (btn3d && !btn3d.disabled) { e.preventDefault(); btn3d.click(); }
    }
  }
});

async function boot(rescan, quiet) {
  if (!TAURI) {
    const bootEl = $("#boot");
    if (bootEl) {
      bootEl.classList.add("err");
      $("#bootT").textContent = "Abrí Modshelf desde la app de escritorio";
      $("#bootS").textContent = "Esta interfaz requiere el entorno de Tauri.";
    }
    return;
  }
  if (!rescan && !store.L) {
    try {
      const c = await TAURI.core.invoke("load_cached");
      if (c) { buildFromLibrary(c); $("#boot")?.remove(); S.conf = null; S.checking = { d: 0, t: 0 }; refreshChrome(); renderView(true); }
    } catch {}
  }
  const bg = !!S.checking;
  const bootEl = bg ? null : ($("#boot") || document.body.appendChild(Object.assign(document.createElement("div"), { className: "boot", id: "boot", innerHTML: '<div><h2 id="bootT">Leyendo tu carpeta Mods…</h2><div class="meter"><i id="bootBar"></i></div><p id="bootS"></p></div>' })));
  if (!bg && rescan) { $("#bootT").textContent = "Volviendo a escanear…"; $("#bootS").textContent = "Solo se leen los archivos que cambiaron."; }
  if (!bg && !rescan) $("#bootS").textContent = "Primero se lee la lista de archivos; las prendas y objetos se completan después, mientras usás la app.";
  const un = await TAURI.event.listen("scan-progress", e => {
    const [d, t] = e.payload;
    if (bg) { S.checking = { d, t }; const el = $("#checkTxt"); if (el) el.textContent = `${d.toLocaleString("es")} de ${t.toLocaleString("es")} archivos`; }
    else { $("#bootBar").style.transform = `scaleX(${t ? Math.min(1, d / t) : 0})`; $("#bootS").textContent = `${d.toLocaleString("es")} de ${t.toLocaleString("es")} archivos`; }
  });
  try {
    const lib = await TAURI.core.invoke("load_library");
    try { S.cacheSize = await TAURI.core.invoke("thumb_cache_size"); } catch {}
    const view = (rescan || bg) && D.root ? rememberView() : null, s = bg ? rememberSel() : null;
    buildFromLibrary(lib);
    if (view) restoreView(view);
    bootEl?.remove();
    if (!rescan && !bg) S.conf = null;
    S.det = lib.pending ? { done: 0, total: lib.pending, doneBytes: 0, totalBytes: lib.pendingBytes, rels: [] } : null;
    setDetLast(Date.now()); detAsked.clear();
    if (S.loc.type === "merge" && !D.merges.has(S.loc.id)) S.loc = { type: "folder", path: "Mods" };
    S.sel.clear(); S.active = null;
    if (s) restoreSel(s);
    S.checking = null;
    refreshChrome(); renderView(true);
    const sc = $("#scroll"); if (sc && s && s.scroll) { sc.scrollTop = s.scroll; drawVisible(); }
    if (!store.L.pending) loadTray();
    // El historial es de cada carpeta Mods y está en disco: se lee en cada escaneo.
    history.refresh();
    if (!rescan) { maybeWelcome(); resumeBisect(); startDlWatch(); }
    if (bg && lib.reindexed) toast(`Mods revisado: ${plural(lib.reindexed, "archivo cambió", "archivos cambiaron")} desde la última vez`);
    if (rescan && !quiet) toast(`Listo: ${plural(lib.reindexed, "archivo leído", "archivos leídos")} de nuevo`);
  } catch (err) {
    if (bg) { S.checking = null; refreshChrome(); toast("No se pudo revisar Mods: " + err); }
    else { bootEl.classList.add("err"); $("#bootT").textContent = "No se pudo leer la carpeta Mods"; $("#bootS").textContent = String(err); bootActions(bootEl); }
  } finally { un(); }
}

/* Si no se pudo leer Mods al abrir (por ejemplo, una PC sin el juego o con Mods en otro lado),
 * se ofrece elegir la carpeta a mano o volver a intentar, en vez de dejar la pantalla sin salida. */
function bootActions(bootEl) {
  const box = bootEl.querySelector(":scope > div");
  if (!box || box.querySelector(".boot-act")) return;
  const act = document.createElement("div");
  act.className = "boot-act";
  act.innerHTML = '<button class="btn primary" id="bootPick">Elegir la carpeta Mods…</button><button class="btn" id="bootRetry">Volver a intentar</button>';
  box.appendChild(act);
  $("#bootRetry").onclick = () => location.reload();
  $("#bootPick").onclick = async () => {
    let dir;
    try { dir = await TAURI.dialog.open({ directory: true, multiple: false, title: "Elegí la carpeta Mods de Los Sims 4" }); } catch (e) { $("#bootS").textContent = "No se pudo abrir el selector: " + e; return; }
    if (!dir) return;
    try { await TAURI.core.invoke("set_mods_dir", { path: Array.isArray(dir) ? dir[0] : dir }); location.reload(); }
    catch (e) { $("#bootS").textContent = String(e); }
  };
}

async function pollGame() {
  if (!TAURI) return;
  try { const open = await TAURI.core.invoke("game_running"); if (open !== S.gameOpen) { S.gameOpen = open; refreshChrome(); } } catch {}
  setTimeout(pollGame, 5000);
}

/* Aviso de versión nueva al abrir: se puede apagar en Ajustes y, si no hay red o todavía no hay
 * versiones publicadas, no dice nada. */
function checkUpdateQuietly() {
  if (!TAURI || APAR.updateCheck === false) return;
  TAURI.core.invoke("check_update").then(u => { if (u.version) { S.update = u; refreshChrome(); } }).catch(() => {});
}

/* Errores de la interfaz al registro local (para «Copiar diagnóstico»), con tope por sesión. */
let uiErrors = 0;
function logUi(message) {
  if (TAURI && uiErrors++ < 20) TAURI.core.invoke("log_ui", { message: String(message) }).catch(() => {});
}
addEventListener("error", e => logUi(`${e.message} (${String(e.filename || "").split("/").pop()}:${e.lineno})`));
addEventListener("unhandledrejection", e => logUi(e.reason?.message || e.reason));

wireSystemThemeListener();
wireThumbFallback();
startAutoThumbs();
startI18n();
wireModalBackdrop();
wirePalette();
wireThumbEvents();
wireTreeEvents();
wirePointerDrag();
wireDetailsEvents();
wireSelbar();
wireNativeDrop(ctDownloads);
boot();
pollGame();
checkUpdateQuietly();
