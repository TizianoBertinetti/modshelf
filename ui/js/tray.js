/* ============================== Tray y quitar CC sin usar en bloque ============================== */
import {
  $, $$, TAURI, D, S, store, TRUSE, TS, TU,
  fmt, esc, plural, isoDate, trayUrl, trayMask, mergeSize, itemThumb, linkTray,
  recorded, toast, blocked, applyGuards, changed, hooks,
} from "./state.js";
import { openModal, closeModal } from "./modals.js";
import { openMerge } from "./explorer.js";
import { open3DSim } from "./viewer3d.js";

const KIND_TR = { household: "Familia", lot: "Terreno", room: "Habitación", other: "Otro" };
const TU_PAGE_SIZE = 100;
const tuKey = m => m.rel || m.id;
const tuIsObjectCat = cat => cat === "Objetos" || cat === "Asientos" || cat === "Iluminación" || cat === "Decoración";

export async function loadTray() {
  if (!TAURI || store.trLoading) return;
  store.trLoading = true; store.trError = "";
  let lib;
  do { // si Mods cambió mientras se leía, los datos ya no sirven
    lib = store.L;
    try { const TR = await TAURI.core.invoke("load_tray"); if (lib === store.L) { store.TR = TR; store.trLib = lib; linkTray(); } }
    catch (e) { store.trError = String(e); }
  } while (lib !== store.L && !store.L.pending && !store.trError);
  store.trLoading = false;
  if (S.view === "tray") hooks.renderView?.(true);
  else if (S.view === "explorer") hooks.renderInsp?.();
}

function trayNames(ks, max = 3) {
  const n = ks.map(k => store.TR.entries[k].name || "Sin nombre");
  return n.length > max ? `${n.slice(0, max).join(", ")} y ${n.length - max} más` : n.length > 1 ? `${n.slice(0, -1).join(", ")} y ${n.at(-1)}` : n[0];
}
export function trayNote(it) {
  const u = TRUSE.get(it.id); if (!u) return "";
  return `<div class="note"><span>Lo usa${u.length > 1 ? "n" : ""} ${plural(u.length, "entrada", "entradas")} de tu Tray: ${esc(trayNames(u))}.</span><button class="btn sm" id="goTray">Ver</button></div>`;
}
export function trayWarn(its) {
  if (!store.TR) return `<div class="note"><span>Todavía no se leyó tu carpeta Tray, así que no se sabe si alguna familia usa estos ítems.</span></div>`;
  const ks = [...new Set(its.flatMap(i => TRUSE.get(i.id) || []))]; if (!ks.length) return "";
  const n = its.filter(i => TRUSE.has(i.id)).length;
  return `<div class="note"><span>${n === its.length && n === 1 ? "Este ítem lo usa" : `${plural(n, "de estos ítems lo usa", "de estos ítems los usan")}`} ${esc(trayNames(ks))} (${plural(ks.length, "entrada", "entradas")} de Tray). Si lo quitás, al ubicarlas en el juego van a aparecer sin esa ropa o ese peinado.</span></div>`;
}

function trayList() {
  const q = TS.q.trim().toLowerCase();
  const list = store.TR.entries.map((e, k) => ({ e, k })).filter(({ e }) => !q || (e.name + " " + e.sims.join(" ") + " " + e.creator).toLowerCase().includes(q));
  return list.sort(TS.sort === "cc" ? (a, b) => b.e.ids.length - a.e.ids.length || a.e.name.localeCompare(b.e.name, "es") : (a, b) => a.e.name.localeCompare(b.e.name, "es", { numeric: true }));
}
function renderTrayRows() {
  const el = $("#trList"); if (!el) return;
  const list = trayList();
  el.innerHTML = list.map(({ e, k }) => `<button class="tr-row ${k === TS.open ? "on" : ""}" data-tr="${k}" aria-current="${k === TS.open}"><div class="tr-ph">${e.image ? `<img src="${trayUrl(e.image)}" alt="" loading="lazy" decoding="async" ${trayMask(e.image)}>` : ""}</div><div style="min-width:0"><div class="t">${esc(e.name || "Sin nombre")}</div><div class="d">${e.sims.length ? plural(e.sims.length, "Sim", "Sims") : KIND_TR[e.kind]}, ${e.ids.length ? plural(e.ids.length, "ítem de CC", "ítems de CC") : "sin CC de Mods"}</div></div></button>`).join("") || '<p class="muted" style="padding:14px;font-size:.94rem">Ninguna familia coincide con la búsqueda.</p>';
  $$("[data-tr]", el).forEach(b => b.onclick = () => {
    TS.open = +b.dataset.tr; $("#trUnused")?.classList.remove("primary");
    $$(".tr-row", el).forEach(r => { const on = r === b; r.classList.toggle("on", on); r.setAttribute("aria-current", on); });
    renderTrayDetail();
  });
}
export function renderTray() {
  const v = $("#view"), TR = store.TR, L = store.L;
  if (!TR && store.trError) {
    v.innerHTML = `<div class="page"><h1>Tray</h1><div class="empty"><div><h3>No se pudo leer tu carpeta Tray</h3><p class="muted" style="margin:6px 0 12px">${esc(store.trError)}</p><button class="btn" id="trRetry">Reintentar</button></div></div></div>`;
    $("#trRetry").onclick = () => { store.trError = ""; renderTray(); };
    return;
  }
  if (TR && store.trLib !== L && !L.pending && !store.trError) loadTray();
  if (!TR) { v.innerHTML = `<div class="page"><h1>Tray</h1><p class="sub">${L && L.pending ? "Primero se terminan de leer los ítems de Mods; después se lee Tray." : "Leyendo tu carpeta Tray…"}</p></div>`; if (L && !L.pending) loadTray(); return; }
  if (!TR.exists || !TR.entries.length) { v.innerHTML = `<div class="page"><h1>Tray</h1><div class="empty"><div><h3>No hay nada guardado en Tray</h3><p class="muted" style="margin-top:6px;font-size:.94rem">Cuando guardes una familia, un terreno o una habitación en la biblioteca del juego, aparece acá con el CC que usa.<br><span class="mono" style="font-size:.88rem">${esc(TR.path)}</span></p></div></div></div>`; return; }
  const withCC = TR.entries.filter(e => e.ids.length).length, used = TRUSE.size;
  if (TS.open == null || (TS.open !== -1 && !TR.entries[TS.open])) TS.open = trayList()[0]?.k ?? null;
  v.innerHTML = `<div class="cf-layout"><aside class="cf-list" aria-label="Entradas de Tray"><div style="padding:14px 14px 10px"><h1 style="font-size:1.38rem">Tray</h1>
    <p class="sub">${plural(TR.entries.length, "entrada", "entradas")}, ${withCC} con CC. ${used.toLocaleString("es")} de tus ${D.items.size.toLocaleString("es")} ítems aparecen en alguna.</p>
    <input class="input" id="trQ" placeholder="Buscar familia, Sim o creador" value="${esc(TS.q)}" style="width:100%;margin-top:10px" aria-label="Buscar en Tray">
    <div style="display:flex;gap:6px;margin-top:8px" role="group" aria-label="Orden"><button class="btn sm ${TS.sort === "name" ? "primary" : ""}" data-trs="name">Por nombre</button><button class="btn sm ${TS.sort === "cc" ? "primary" : ""}" data-trs="cc">Más CC primero</button></div>
    <button class="btn sm ${TS.open === -1 ? "primary" : ""}" id="trUnused" style="margin-top:8px;width:100%;justify-content:center">CC que no usa ninguna familia</button></div>
    <div id="trList"></div></aside><section class="page" id="trDetail"></section></div>`;
  $("#trQ").oninput = e => { TS.q = e.target.value; renderTrayRows(); };
  $$("[data-trs]").forEach(b => b.onclick = () => { TS.sort = b.dataset.trs; renderTray(); });
  $("#trUnused").onclick = () => { TS.open = -1; renderTray(); };
  renderTrayRows(); renderTrayDetail();
}

function tuBlockedReason() {
  if (store.L && store.L.pending) return "Todavía se están leyendo archivos de tu carpeta Mods, así que esta lista de CC sin usar puede estar incompleta. Esperá a que termine el escaneo para quitar ítems en bloque.";
  if (!store.TR) return "Todavía no se leyó tu carpeta Tray, así que no se sabe qué CC usan tus familias.";
  if (store.trLib !== store.L) return "Tus mods cambiaron y se está volviendo a leer Tray. Esperá un momento.";
  return null;
}
function renderTrayUnused(el, focusSel) {
  const rawRows = [...D.merges.values()].map(m => {
    const its = m.items.map(id => D.items.get(id)).filter(Boolean);
    const unused = its.filter(i => !TRUSE.has(i.id));
    return { m, total: its.length, unused, un: unused.length, size: mergeSize(m.id) };
  }).filter(r => r.un);

  const catCounts = new Map(), creatorCounts = new Map();
  rawRows.forEach(r => r.unused.forEach(i => {
    catCounts.set(i.cat, (catCounts.get(i.cat) || 0) + 1);
    creatorCounts.set(i.creator, (creatorCounts.get(i.creator) || 0) + 1);
  }));
  for (const cat of catCounts.keys()) {
    if (!TU.seenCats.has(cat)) {
      TU.seenCats.add(cat);
      if (!tuIsObjectCat(cat)) TU.cats.add(cat);
    }
  }
  if (TU.creator && !creatorCounts.has(TU.creator)) TU.creator = "";

  const catList = [...catCounts.entries()].sort((a, b) => (tuIsObjectCat(a[0]) ? 1 : 0) - (tuIsObjectCat(b[0]) ? 1 : 0) || b[1] - a[1] || a[0].localeCompare(b[0], "es"));
  const creatorList = [...creatorCounts.entries()].sort((a, b) => a[0].localeCompare(b[0], "es"));
  const rows = rawRows.map(r => ({ ...r, sel: r.unused.filter(i => TU.cats.has(i.cat) && (!TU.creator || i.creator === TU.creator)) }))
    .sort((a, b) => ((b.sel.length > 0) - (a.sel.length > 0)) || b.sel.length - a.sel.length || b.un - a.un || b.size - a.size);

  const matchingRows = rows.filter(r => r.sel.length > 0);
  const selectedRows = matchingRows.filter(r => !TU.excluded.has(tuKey(r.m)));
  const selItems = selectedRows.reduce((a, r) => a + r.sel.length, 0);
  const selFiles = selectedRows.length;
  const backupBytes = selectedRows.reduce((a, r) => a + r.size, 0);
  const emptyFiles = selectedRows.filter(r => r.sel.length === r.total && !r.m.loose).length;

  const totalPages = Math.max(1, Math.ceil(rows.length / TU_PAGE_SIZE));
  TU.page = Math.max(0, Math.min(TU.page, totalPages - 1));
  const start = TU.page * TU_PAGE_SIZE, pageRows = rows.slice(start, start + TU_PAGE_SIZE);

  const n = rawRows.reduce((a, r) => a + r.un, 0), whole = rawRows.filter(r => r.un === r.total);
  const blockMsg = tuBlockedReason(), canRemove = !blockMsg && selItems > 0 && !TU.busy, hasObjects = catList.some(([c]) => tuIsObjectCat(c));

  el.innerHTML = `<h1>CC que no usa ninguna familia de Tray</h1>
   <p class="sub">${n.toLocaleString("es")} de ${D.items.size.toLocaleString("es")} ítems, en ${plural(rows.length, "archivo", "archivos")}. En ${whole.length.toLocaleString("es")} de ellos no se usa nada (${fmt(whole.reduce((a, r) => a + r.size, 0))}).</p>
   <div class="note" style="margin-top:12px"><span>Esto mira solo tu carpeta Tray. No incluye las familias de tus partidas guardadas, el CC que usás al crear Sims nuevos, ni los detalles de piel o reemplazos que el juego aplica a todos. Antes de quitar algo, revisá que de verdad no lo uses.</span></div>
   <section class="panel tu-bulk" aria-label="Quitar en bloque">
     <div class="panel-h"><span>Quitar en bloque</span><span class="panel-acts"><button type="button" class="btn sm ghost" id="tuCatsCas">Solo CAS</button><button type="button" class="btn sm ghost" id="tuCatsAll">Todas</button><button type="button" class="btn sm ghost" id="tuCatsNone">Ninguna</button></span></div>
     <div class="tu-bulk-b">
       ${blockMsg ? `<div class="alert" role="alert" style="margin:0"><span>${esc(blockMsg)}</span></div>` : ""}
       <div>
         <div class="set-lbl" style="margin-bottom:6px">Categorías a quitar</div>
         <div class="tu-cats" role="group" aria-label="Filtrar por categoría">${catList.map(([cat, cnt]) => `<label class="tu-cat ${tuIsObjectCat(cat) ? "obj-cat" : ""}"><input type="checkbox" data-tucat="${esc(cat)}" ${TU.cats.has(cat) ? "checked" : ""}><span>${esc(cat)}</span><span class="cnt">(${cnt.toLocaleString("es")})</span></label>`).join("") || '<span class="muted">No hay ítems sin usar.</span>'}</div>
         ${hasObjects ? `<div class="tu-note-inline">※ Los objetos que tenés en terrenos de tus partidas guardadas no aparecen en Tray.</div>` : ""}
       </div>
       <div class="tu-controls">
         <label class="set-lbl" for="tuCreator">Creador</label>
         <select class="select" id="tuCreator" aria-label="Filtrar por creador"><option value="">Todos los creadores (${creatorList.length.toLocaleString("es")})</option>${creatorList.map(([cr, cnt]) => `<option value="${esc(cr)}" ${TU.creator === cr ? "selected" : ""}>${esc(cr)} (${cnt.toLocaleString("es")})</option>`).join("")}</select>
       </div>
       <div class="tu-summary" aria-live="polite" aria-atomic="true">
         <div class="tu-sum-item"><b>${selItems.toLocaleString("es")}</b><span>${selItems === 1 ? "ítem elegido" : "ítems elegidos"}</span></div>
         <div class="tu-sum-item"><b>${selFiles.toLocaleString("es")}</b><span>${selFiles === 1 ? "archivo que se toca" : "archivos que se tocan"}${emptyFiles ? ` (${emptyFiles} ${emptyFiles === 1 ? "queda vacío" : "quedan vacíos"})` : ""}</span></div>
         <div class="tu-sum-item"><b>${backupBytes ? fmt(backupBytes) : "0 KB"}</b><span>en copias de seguridad</span></div>
       </div>
       <div class="tu-bar">
         <div style="display:flex;gap:6px;flex-wrap:wrap">
           <button type="button" class="btn sm" id="tuCheckAll" ${matchingRows.length ? "" : "disabled"}>Marcar todos (${matchingRows.length.toLocaleString("es")})</button>
           <button type="button" class="btn sm" id="tuUncheckAll" ${selFiles ? "" : "disabled"}>Desmarcar todos</button>
         </div>
         <button type="button" class="btn danger" data-write data-real id="tuRemoveBtn" ${canRemove ? "" : 'data-off="1"'}>Quitar ${selItems.toLocaleString("es")} ${selItems === 1 ? "ítem" : "ítems"}…</button>
       </div>
     </div>
   </section>
   <div class="panel" style="margin-top:12px">
     <div class="panel-h"><span>Archivos con CC sin usar (${rows.length.toLocaleString("es")})</span><span class="muted" style="font-weight:500;font-size:.86rem">tamaño del archivo completo</span></div>
     ${pageRows.map(r => {
       const fk = tuKey(r.m), hasMatch = r.sel.length > 0, checked = hasMatch && !TU.excluded.has(fk);
       const countTxt = !hasMatch ? `0 según filtros (${r.un.toLocaleString("es")} sin usar)`
         : r.sel.length === r.un ? `${r.un.toLocaleString("es")} de ${r.total.toLocaleString("es")} sin usar`
         : `<b>${r.sel.length.toLocaleString("es")}</b> a quitar (${r.un.toLocaleString("es")} de ${r.total.toLocaleString("es")} sin usar)`;
       return `<div class="tu-row ${hasMatch ? "" : "off"}">
         <input type="checkbox" data-tuf="${esc(fk)}" ${checked ? "checked" : ""} ${hasMatch ? "" : "disabled"} aria-label="Incluir ${esc(r.m.name)} (${plural(r.sel.length, "ítem", "ítems")} a quitar)">
         <span class="nm" title="${esc(r.m.rel || r.m.name)}">${esc(r.m.name)}</span>
         <span class="muted" style="font-size:.88rem">${countTxt}</span>
         <span class="mono muted" style="text-align:right;min-width:74px">${fmt(r.size)}</span>
         <button type="button" class="btn sm" data-unm="${esc(r.m.id)}">Ver</button>
       </div>`;
     }).join("") || (D.items.size ? '<div class="empty" style="padding:32px"><h3>Todo el CC está en uso</h3><p>Todas tus prendas y objetos aparecen en alguna familia de Tray.</p></div>' : '<div class="empty" style="padding:32px"><h3>No hay CC en tu carpeta Mods</h3><p>Cuando instales ropa, pelo u objetos, acá vas a ver cuáles no usa ninguna familia.</p></div>')}
     ${rows.length > TU_PAGE_SIZE ? `<div class="tu-pager">
       <span>Mostrando ${(start + 1).toLocaleString("es")}–${Math.min(rows.length, start + TU_PAGE_SIZE).toLocaleString("es")} de ${rows.length.toLocaleString("es")} archivos · ${selFiles.toLocaleString("es")} marcados en total</span>
       <div class="r">
         <button type="button" class="btn sm" id="tuPrev" ${TU.page <= 0 ? "disabled" : ""}>Anterior</button>
         <span class="mono">Página ${TU.page + 1} de ${totalPages}</span>
         <button type="button" class="btn sm" id="tuNext" ${TU.page >= totalPages - 1 ? "disabled" : ""}>Siguiente</button>
       </div>
     </div>` : ""}
   </div>`;

  applyGuards(el);
  const rer = sel => { renderTrayUnused(el, sel); };
  $$("[data-tucat]", el).forEach(cb => cb.onchange = () => {
    const cat = cb.dataset.tucat;
    cb.checked ? TU.cats.add(cat) : TU.cats.delete(cat);
    TU.page = 0; rer(`[data-tucat="${CSS.escape(cat)}"]`);
  });
  $("#tuCatsCas", el).onclick = () => { TU.cats.clear(); catList.forEach(([c]) => { if (!tuIsObjectCat(c)) TU.cats.add(c); }); TU.page = 0; rer("#tuCatsCas"); };
  $("#tuCatsAll", el).onclick = () => { TU.cats.clear(); catList.forEach(([c]) => TU.cats.add(c)); TU.page = 0; rer("#tuCatsAll"); };
  $("#tuCatsNone", el).onclick = () => { TU.cats.clear(); TU.page = 0; rer("#tuCatsNone"); };
  $("#tuCreator", el).onchange = e => { TU.creator = e.target.value; TU.page = 0; rer("#tuCreator"); };
  $("#tuCheckAll", el).onclick = () => { matchingRows.forEach(r => TU.excluded.delete(tuKey(r.m))); rer("#tuCheckAll"); };
  $("#tuUncheckAll", el).onclick = () => { matchingRows.forEach(r => TU.excluded.add(tuKey(r.m))); rer("#tuUncheckAll"); };
  $$("[data-tuf]", el).forEach(cb => cb.onchange = () => {
    const fk = cb.dataset.tuf;
    cb.checked ? TU.excluded.delete(fk) : TU.excluded.add(fk);
    rer(`[data-tuf="${CSS.escape(fk)}"]`);
  });
  if ($("#tuPrev", el)) $("#tuPrev", el).onclick = () => { if (TU.page > 0) { TU.page--; rer("#tuPrev"); el.scrollTop = 0; } };
  if ($("#tuNext", el)) $("#tuNext", el).onclick = () => { if (TU.page < totalPages - 1) { TU.page++; rer("#tuNext"); el.scrollTop = 0; } };
  $$("[data-unm]", el).forEach(b => b.onclick = () => { openMerge(b.dataset.unm); S.f.tray = "unused"; hooks.renderView?.(true); });
  $("#tuRemoveBtn", el).onclick = () => openBulkRemoveUnused(selectedRows);
  if (focusSel) $(focusSel, el)?.focus({ preventScroll: true });
}
async function openBulkRemoveUnused(selectedRows) {
  if (TU.busy || TU.opening || blocked()) return;
  const blockMsg = tuBlockedReason();
  if (blockMsg) { toast(blockMsg); return; }
  if (!selectedRows.length) return;
  const groups = selectedRows.map(r => ({
    p: r.m.p, rel: r.m.rel || r.m.name, name: r.m.name, size: r.size,
    roots: r.sel.map(i => i.tgi), count: r.sel.length, empty: r.sel.length === r.total && !r.m.loose,
  }));
  const totalItems = groups.reduce((a, g) => a + g.count, 0), backupBytes = groups.reduce((a, g) => a + g.size, 0), emptyCount = groups.filter(g => g.empty).length;
  let freeBytes = null, spaceErr = "";
  TU.opening = true;
  try {
    if (TAURI) { try { freeBytes = await TAURI.core.invoke("free_space"); } catch (e) { spaceErr = String(e); } }
  } finally { TU.opening = false; }
  if (TU.busy) return;
  const limitBytes = typeof freeBytes === "number" && Number.isFinite(freeBytes) ? freeBytes * 0.9 : null;
  const noSpace = limitBytes !== null && backupBytes > limitBytes, blockedSpace = noSpace || !!spaceErr, shown = groups.slice(0, 8);
  openModal(`<div class="modal-h">
    <h2>¿Quitar ${plural(totalItems, "ítem", "ítems")} de ${plural(groups.length, "archivo", "archivos")}?</h2>
    <p>Las mallas y texturas que comparten con otros ítems del mismo archivo se conservan.${emptyCount ? ` <b>${plural(emptyCount, "archivo queda vacío y sale", "archivos quedan vacíos y salen")} de Mods.</b>` : ""}</p>
  </div>
  <div class="modal-b">
    <div class="summary">
      <div><b>${totalItems.toLocaleString("es")}</b><span>${totalItems === 1 ? "ítem a quitar" : "ítems a quitar"}</span></div>
      <div><b>${groups.length.toLocaleString("es")}</b><span>${groups.length === 1 ? "archivo" : "archivos"}${emptyCount ? ` (${emptyCount} ${emptyCount === 1 ? "sale" : "salen"} de Mods)` : ""}</span></div>
      <div><b>${fmt(backupBytes)}</b><span>copias${typeof freeBytes === "number" ? ` · ${fmt(freeBytes)} libres` : ""}</span></div>
    </div>
    ${spaceErr ? `<div class="alert" role="alert"><span>No se pudo comprobar el espacio libre en el disco de copias de seguridad (${esc(spaceErr)}). Por seguridad no se puede continuar.</span></div>` : ""}
    ${noSpace ? `<div class="alert" role="alert"><span>No alcanza el espacio libre para las copias de seguridad: ocupan <b>${fmt(backupBytes)}</b> y quedan <b>${fmt(freeBytes)}</b> libres (supera el 90 % disponible: ${fmt(Math.floor(limitBytes))}). Desmarcá algunos archivos o liberá espacio en disco antes de seguir.</span></div>` : ""}
    <div style="margin:8px 0">${shown.map(g => `<div class="pick" style="cursor:default"><span class="f" title="${esc(g.rel)}">${esc(g.name)}</span>${g.empty ? '<span class="tag amber">Sale de Mods</span>' : ""}<span class="muted" style="font-size:.86rem">${plural(g.count, "ítem", "ítems")}</span><span class="sz">${fmt(g.size)}</span></div>`).join("")}${groups.length > shown.length ? `<p class="muted" style="font-size:.88rem;margin:4px 0">y ${plural(groups.length - shown.length, "archivo más", "archivos más")}</p>` : ""}</div>
    <div class="note"><span>Esto mira solo tu carpeta Tray. No incluye las familias de tus partidas guardadas, el CC que usás al crear Sims nuevos, ni los detalles de piel o reemplazos por defecto.</span></div>
    <p class="muted" style="font-size:.88rem;margin-top:8px">Antes de reescribir cada archivo, el original se guarda completo en <span class="mono">The Sims 4\\Modshelf_Backups</span>, fuera de Mods.</p>
  </div>
  <div class="modal-f">
    <span class="muted" style="font-size:.88rem">Podés deshacer todo junto con Ctrl+Z.</span>
    <div class="r">
      <button type="button" class="btn" data-close>Cancelar</button>
      <button type="button" class="btn danger" data-write data-real id="tuConfirmOk" ${blockedSpace ? 'data-off="1"' : ""}>Quitar ${plural(totalItems, "ítem", "ítems")}</button>
    </div>
  </div>`, { wide: true, kind: "remove-bulk-confirm" });
  $("#tuConfirmOk").onclick = () => runBulkRemoveUnused(groups, totalItems);
}
async function runBulkRemoveUnused(groups, totalItems) {
  if (TU.busy || blocked() || tuBlockedReason()) return;
  if (!TAURI) { toast("Quitar en bloque solo está disponible en la app instalada."); return; }
  TU.busy = true;
  openModal(`<div class="modal-h">
    <h2>Quitando ${plural(totalItems, "ítem", "ítems")}…</h2>
    <p>Cada archivo se copia primero a <span class="mono">Modshelf_Backups</span> antes de reescribirse. Esperá a que termine.</p>
  </div>
  <div class="modal-b">
    <div class="progress" id="tuProgBar" role="progressbar" aria-label="Avance de eliminación" aria-valuemin="0" aria-valuemax="${groups.length}" aria-valuenow="0"><i></i></div>
    <div id="tuProgTxt" aria-live="polite" aria-atomic="true" style="margin-top:10px;font-weight:600">0 de ${groups.length.toLocaleString("es")} ${groups.length === 1 ? "archivo" : "archivos"}…</div>
    <div id="tuProgFile" class="mono muted" style="font-size:.88rem;margin-top:4px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap">Preparando…</div>
  </div>
  <div class="modal-f">
    <span class="muted" style="font-size:.88rem">No cierres la ventana mientras se escriben los archivos.</span>
    <div class="r"><button type="button" class="btn" disabled>Quitando…</button></div>
  </div>`, { kind: "remove-bulk-prog" });
  let unlisten = null;
  try {
    unlisten = await TAURI.event.listen("remove-progress", e => {
      const payload = Array.isArray(e.payload) ? e.payload : [0, groups.length, ""];
      const doneN = Number(payload[0]) || 0, totalN = Number(payload[1]) || groups.length, rel = payload[2] || "";
      const pct = totalN ? Math.min(100, Math.round(doneN / totalN * 100)) : 0;
      const bar = $("#tuProgBar");
      if (bar) {
        bar.setAttribute("aria-valuenow", String(doneN));
        bar.setAttribute("aria-valuemax", String(totalN));
        const fill = bar.querySelector("i"); if (fill) fill.style.transform = `scaleX(${pct / 100})`;
      }
      const txt = $("#tuProgTxt"); if (txt) txt.textContent = `${doneN.toLocaleString("es")} de ${totalN.toLocaleString("es")} ${totalN === 1 ? "archivo" : "archivos"} (${pct} %)`;
      const f = $("#tuProgFile"); if (f) f.textContent = rel;
    });
    const res = await TAURI.core.invoke("remove_items_bulk", { groups: groups.map(g => ({ p: g.p, roots: g.roots })) });
    const done = Array.isArray(res?.done) ? res.done : [], failed = Array.isArray(res?.failed) ? res.failed : [];
    TU.busy = false;
    if (done.length) {
      const removedItems = done.reduce((a, r) => a + (r.removedItems || 0), 0);
      const freed = done.reduce((a, r) => a + Math.max(0, (r.sizeBefore || 0) - (r.sizeAfter || 0)), 0);
      const emptied = done.filter(r => !r.sizeAfter).length;
      const rels = done.map(r => r.rel);
      changed();
      const canUndo = await recorded();
      if (!failed.length) closeModal();
      await hooks.refreshFiles?.(rels);
      toast(`Se ${removedItems === 1 ? "quitó 1 ítem" : `quitaron ${removedItems.toLocaleString("es")} ítems`} de ${plural(done.length, "archivo", "archivos")}: ${fmt(freed)} liberados${emptied ? ` (${plural(emptied, "archivo quedó vacío", "archivos quedaron vacíos")})` : ""}`, { undo: canUndo });
    }
    if (failed.length) {
      openModal(`<div class="modal-h">
        <h2>${done.length ? "Algunos archivos no se pudieron modificar" : "No se pudieron modificar los archivos"}</h2>
        <p>${done.length ? `Se actualizaron ${plural(done.length, "archivo", "archivos")} sin problemas (podés deshacerlo con Ctrl+Z), pero ${plural(failed.length, "archivo falló", "archivos fallaron")}:` : `Fallaron ${plural(failed.length, "archivo", "archivos")}:`}</p>
      </div>
      <div class="modal-b">
        <div class="panel" style="overflow-x:auto">
          <table><thead><tr><th>Archivo</th><th>Motivo</th></tr></thead>
          <tbody>${failed.map(([rel, err]) => `<tr><td class="mono" style="font-size:.88rem;word-break:break-all">${esc(rel)}</td><td style="color:var(--err-ink)">${esc(err)}</td></tr>`).join("")}</tbody></table>
        </div>
      </div>
      <div class="modal-f"><span></span><div class="r"><button type="button" class="btn primary" data-close>Cerrar</button></div></div>`, { wide: true, kind: "remove-bulk-fail" });
    } else if (!done.length) { closeModal(); toast("No se quitó ningún ítem."); }
    else { const ret = $("#tuRemoveBtn") || $("#trUnused"); if (ret && !$("#backdrop").classList.contains("show")) ret.focus({ preventScroll: true }); }
  } catch (err) {
    TU.busy = false; closeModal(); toast("No se pudo quitar en bloque: " + err);
  } finally { TU.busy = false; if (unlisten) unlisten(); }
}
function renderTrayDetail() {
  const el = $("#trDetail"); if (!el) return;
  if (TS.open === -1) {
    $$(".tr-row").forEach(r => { r.classList.remove("on"); r.setAttribute("aria-current", false); });
    renderTrayUnused(el);
    return;
  }
  const e = store.TR.entries[TS.open];
  if (!e) { el.innerHTML = '<div class="empty">Elegí una familia de la lista.</div>'; return; }
  const its = e.ids.map(id => D.items.get(id)).filter(Boolean), files = new Map();
  its.forEach(i => { if (!files.has(i.merge)) files.set(i.merge, []); files.get(i.merge).push(i); });
  const sgi = e.simImages || [];
  el.innerHTML = `<div style="display:flex;gap:20px;flex-wrap:wrap;align-items:flex-start"><div class="tr-hero">${e.image ? `<img src="${trayUrl(e.image)}" alt="Foto de ${esc(e.name)}" ${trayMask(e.image)}>` : ""}</div>
     <div style="flex:1;min-width:220px"><h1>${esc(e.name || "Sin nombre")}</h1><p class="sub">${KIND_TR[e.kind]}${e.creator ? ` de ${esc(e.creator)}` : ""}, guardada el ${isoDate(e.modified)}</p>
     ${e.description ? `<p style="margin-top:10px;font-size:1rem;white-space:pre-line;max-width:60ch">${esc(e.description)}</p>` : ""}
     ${e.error ? `<div class="alert"><span>${esc(e.error)}</span></div>` : ""}</div></div>
   ${e.sims.length ? `<div class="tr-sims">${e.sims.map((n, j) => { const s = sgi[j]; return `<div class="tr-sim"><div class="p">${s ? `<img src="${trayUrl(s)}" alt="" loading="lazy" ${trayMask(s)}>` : `<div style="height:100%;display:grid;place-items:center;font-size:2.2rem;font-weight:700;color:var(--text-muted)" title="El juego no guardó retrato de este Sim">${esc([...n][0] || "?")}</div>`}</div>${esc(n)}<button class="btn sm" data-sim3d="${j}" style="margin-top:4px;width:100%;justify-content:center">Ver en 3D</button></div>`; }).join("")}</div>` : ""}
   <h2 style="font-size:1.15rem;margin:18px 0 2px">CC de tu carpeta Mods que usa${its.length ? ` (${its.length.toLocaleString("es")})` : ""}</h2>
   <p class="sub" style="margin-bottom:10px">${its.length ? "Si quitás alguno, al ubicar esta familia en el juego va a aparecer sin esa ropa, ese peinado o ese maquillaje." : "No usa ningún ítem de tu carpeta Mods: solo contenido del juego."}${store.L && store.L.pending ? " Todavía se están leyendo algunos archivos de Mods, así que puede faltar CC en la lista." : ""}</p>
   ${[...files].map(([mid, list]) => { const m = D.merges.get(mid); return `<div class="panel" style="margin-bottom:10px"><div class="panel-h"><span title="${esc(m.rel)}">${esc(m.name)}</span><span class="muted" style="font-weight:500;font-size:.9rem">${plural(list.length, "ítem", "ítems")}</span></div>
     <div class="tr-cc">${list.map(i => `<button data-goi="${i.id}" title="${esc(i.name)}"><div class="th">${itemThumb(i)}</div><span class="n">${esc(i.short)}</span><span class="muted">${esc(i.cat)}</span></button>`).join("")}</div></div>`; }).join("")}`;
  $$("[data-goi]", el).forEach(b => b.onclick = () => { const i = D.items.get(b.dataset.goi); if (i) openMerge(i.merge, i.id); });
  $$("[data-sim3d]", el).forEach(b => b.onclick = () => open3DSim(TS.open, +b.dataset.sim3d));
}
