/* ============================== Operaciones de escritura en Mods ============================== */
import {
  $, $$, TAURI, CAP, D, S, store, TYPE_NAMES,
  fmt, esc, midTrim, plural, meterClass, debounce, baseName, dirOf, isoDate, pkgName, touched,
  itemThumb, pushUndo, toast, blocked, applyGuards, changed, hooks,
} from "./state.js";
import { openModal, closeModal } from "./modals.js";

/* ------------------------------ Quitar ítems ------------------------------ */
export function openRemove() {
  if (blocked()) return;
  const ids = hooks.selectedIds?.() || [];
  if (!ids.length) return;
  const its = ids.map(id => D.items.get(id)), sz = its.reduce((a, b) => a + b.size, 0), m = D.merges.get(S.loc.id);
  const all = its.length === m.items.length, n = plural(its.length, "ítem", "ítems");
  openModal(`<div class="modal-h"><h2>¿Quitar ${n} de ${esc(m.name)}?</h2><p>El archivo queda hasta ${fmt(sz)} más liviano. Las mallas y texturas que comparten con otros ítems del archivo se conservan.${all && !m.loose ? " Es todo lo que tiene, así que el archivo sale de Mods." : ""}</p>${hooks.trayWarn?.(its) || ""}</div>
   <div class="modal-b">${its.slice(0, 6).map(i => `<div class="pick" style="cursor:default"><div class="th" style="width:36px;height:36px;border-radius:var(--radius-sm);overflow:hidden;flex:none">${itemThumb(i)}</div><span class="f">${esc(i.short)}</span><span class="sz">${fmt(i.size)}</span></div>`).join("")}${its.length > 6 ? `<p class="muted" style="font-size:.94rem;margin:4px 0">y ${its.length - 6} más</p>` : ""}
   <p class="muted" style="font-size:.94rem;margin-top:10px">Antes de reescribirlo, el archivo original se guarda completo en <span class="mono">The Sims 4\\Modshelf_Backups</span>, fuera de Mods.</p></div>
   <div class="modal-f"><span class="muted" style="font-size:.9rem">Podés deshacerlo con Ctrl+Z.</span><div class="r"><button class="btn" data-close>Cancelar</button><button class="btn danger" data-write data-real id="rmOk">Quitar ${n}</button></div></div>`);
  $("#rmOk").onclick = async () => {
    if (blocked()) return;
    const b = $("#rmOk"); b.disabled = true; b.textContent = "Quitando…";
    try {
      const r = await TAURI.core.invoke("remove_items", { p: m.p, roots: its.map(i => i.tgi) });
      closeModal(); S.sel.clear(); S.active = null; changed();
      const what = `quitar ${plural(r.removedItems, "ítem", "ítems")} de ${m.name}`;
      pushUndo(what, async () => {
        try { await TAURI.core.invoke("undo_change", { restores: [[r.rel, r.backup]], created: [] }); S.cacheDirty = true; await hooks.refreshFiles?.(touched(r)); }
        catch (e) { toast("No se pudo deshacer: " + e); }
      });
      await hooks.refreshFiles?.(touched(r));
      toast(r.sizeAfter ? `Se ${r.removedItems === 1 ? "quitó 1 ítem" : `quitaron ${r.removedItems} ítems`} de ${m.name}: ${fmt(r.sizeBefore - r.sizeAfter)} menos` : `${m.name} quedó vacío y salió de Mods`, { undo: true });
    } catch (e) {
      if (document.contains(b)) { b.disabled = false; b.textContent = `Quitar ${n}`; }
      toast("No se pudo quitar: " + e);
    }
  };
}

/* ------------------------------ Asistente de combinar ------------------------------ */
function allPackages() {
  return store.L.packages.map((P, p) => {
    const m = D.merges.get("m" + p);
    return { p, name: baseName(P.rel), rel: P.rel, folder: dirOf(P.rel), size: P.size, items: m ? m.items.length : 0, merged: /^merged/i.test(baseName(P.rel)), error: P.error, modified: P.modified };
  });
}
function suggestMergeName(folder) {
  const last = folder.split("/").pop(), base = "Merged_" + (folder === "Mods" ? "Mods" : last).replace(/[^A-Za-z0-9]+/g, "_").replace(/^_|_$/g, "");
  const used = allPackages().filter(x => x.folder === folder && x.name.toLowerCase().startsWith(base.toLowerCase() + "_")).map(x => parseInt(x.name.slice(base.length + 1), 10) || 0);
  return `${base}_${String(Math.max(0, ...used) + 1).padStart(2, "0")}`;
}
export function openWizard(opts = {}) {
  if (blocked()) return;
  const m = opts.mergeId ? D.merges.get(opts.mergeId) : null;
  const folder = opts.folder || (m ? m.folder : S.loc.type === "folder" ? S.loc.path : S.loc.type === "merge" ? D.merges.get(S.loc.id).folder : "Mods");
  const pk = allPackages();
  const picked = new Set(opts.folder ? pk.filter(x => x.folder === folder && !x.merged && !x.error).map(x => x.p) : []);
  store.WZ = { step: 0, folder, q: "", picked, mode: m ? "existing" : "new", existing: m ? m.p : null, name: suggestMergeName(folder), groups: null, choice: {}, busy: false, scope: "folder" };
  renderWZ();
}
function wzCandidates() {
  const WZ = store.WZ, q = WZ.q.trim().toLowerCase();
  return allPackages().filter(x => !x.error && x.p !== WZ.existing && (WZ.scope === "all" || x.folder === WZ.folder || x.folder.startsWith(WZ.folder + "/")) && (!q || x.rel.toLowerCase().includes(q)));
}
function wzTotal() {
  const WZ = store.WZ, pk = store.L.packages;
  let s = [...WZ.picked].reduce((a, p) => a + pk[p].size, 0);
  if (WZ.mode === "existing" && WZ.existing != null) s += pk[WZ.existing].size;
  return s;
}
function wzFiles() {
  const WZ = store.WZ;
  return [...(WZ.mode === "existing" && WZ.existing != null ? [WZ.existing] : []), ...[...WZ.picked].filter(p => p !== WZ.existing)];
}
function itemByKey(key, files) {
  for (const p of files) {
    const m = D.merges.get("m" + p);
    if (!m) continue;
    for (const id of m.items) { const i = D.items.get(id); if (i.tgi === key) return i; }
  }
  return null;
}
function renderWZ(focusSel) {
  const WZ = store.WZ, steps = ["Archivos", "Destino", "Repetidos"], n = WZ.picked.size, total = wzTotal();
  let body = "", next = "Siguiente", nextOk = true;
  if (WZ.step === 0) {
    const c = wzCandidates(), shown = c.slice(0, 400);
    body = `<p class="muted" style="font-size:.94rem;margin-bottom:8px">Elegí los .package que querés juntar. Los .ts4script no se pueden combinar y no aparecen.</p>
     <div style="display:flex;gap:8px;margin-bottom:8px;flex-wrap:wrap"><input class="input" id="wzQ" placeholder="Filtrar por nombre o carpeta" value="${esc(WZ.q)}" style="flex:1;min-width:200px">
      <select class="select" id="wzScope"><option value="folder" ${WZ.scope === "folder" ? "selected" : ""}>En ${esc(WZ.folder.split("/").pop())}</option><option value="all" ${WZ.scope === "all" ? "selected" : ""}>En toda la carpeta Mods</option></select>
      <button class="btn sm" id="wzLoose">Elegir los que no son merges</button>${n ? `<button class="btn sm" id="wzNone">Ninguno</button>` : ""}</div>
     <div style="max-height:46vh;overflow:auto">${shown.map(x => `<label class="pick"><input type="checkbox" data-wp="${x.p}" ${WZ.picked.has(x.p) ? "checked" : ""}><span class="f" title="${esc(x.rel)}">${esc(x.name)}${x.folder !== WZ.folder ? ` <span class="muted">· ${esc(x.folder.replace(/^Mods\/?/, ""))}</span>` : ""}</span>${x.merged ? '<span class="tag purple">Merge</span>' : ""}<span class="sz">${x.items ? plural(x.items, "ítem", "ítems") + " · " : ""}${fmt(x.size)}</span></label>`).join("") || '<div class="muted" style="padding:10px">Nada coincide.</div>'}
      ${c.length > shown.length ? `<p class="muted" style="font-size:.9rem">Se muestran 400 de ${c.length}. Filtrá para ver el resto.</p>` : ""}</div>`;
    nextOk = n >= (WZ.mode === "existing" ? 1 : 2);
  } else if (WZ.step === 1) {
    const merges = allPackages().filter(x => x.merged && !x.error && !WZ.picked.has(x.p) && (x.folder === WZ.folder || x.folder.startsWith(WZ.folder + "/")));
    const over = total > CAP;
    body = `<label class="opt"><input type="radio" name="wzMode" value="new" ${WZ.mode === "new" ? "checked" : ""}><div style="flex:1"><b>Merge nuevo</b><div class="muted" style="font-size:.9rem;margin:2px 0 6px">En ${esc(WZ.folder)}</div><div style="display:flex;align-items:center;gap:6px"><input class="input" id="wzName" value="${esc(WZ.name)}" ${WZ.mode === "new" ? "" : "disabled"} aria-label="Nombre del merge nuevo" style="flex:1"><span class="muted" style="font-size:.9rem">.package</span></div></div></label>
     <label class="opt ${merges.length ? "" : "disabled"}"><input type="radio" name="wzMode" value="existing" ${WZ.mode === "existing" ? "checked" : ""} ${merges.length ? "" : "disabled"}><div style="flex:1"><b>Sumar a un merge que ya tenés</b><div class="muted" style="font-size:.9rem;margin:2px 0 6px">${merges.length ? "Se reescribe con los archivos nuevos adentro." : "No hay merges en esta carpeta."}</div>
      ${merges.length ? `<select class="select" id="wzExisting" ${WZ.mode === "existing" ? "" : "disabled"} style="width:100%">${merges.map(x => `<option value="${x.p}" ${WZ.existing === x.p ? "selected" : ""}>${esc(x.name)} (${fmt(x.size)})</option>`).join("")}</select>` : ""}</div></label>
     <div class="cap" style="margin-top:12px"><div class="meter"><i class="${meterClass(total)}" style="width:${Math.min(100, total / CAP * 100)}%"></i></div><span>${fmt(total)} en total${over ? ": supera los 500 MB recomendados. Funciona igual, pero un merge muy grande es más lento de abrir en Sims 4 Studio y de reescribir." : ""}</span></div>`;
    nextOk = WZ.mode === "new" ? !!WZ.name.trim() : WZ.existing != null;
  } else {
    const files = wzFiles();
    if (!WZ.groups) { body = '<div class="empty" style="padding:30px"><h3>Buscando recursos repetidos…</h3><p>Se leen solo los índices, no los datos.</p></div>'; nextOk = false; }
    else if (!WZ.groups.length) body = `<div class="empty" style="padding:30px"><h3>No hay recursos repetidos</h3><p>Los ${files.length} archivos no comparten ninguna clave. Se pueden juntar sin elegir nada.</p></div>`;
    else body = `<p class="muted" style="font-size:.94rem;margin-bottom:8px">Estos recursos están en más de un archivo y en el merge entra una sola copia. Por defecto se conserva la del archivo más nuevo.</p>
      <div style="max-height:50vh;overflow:auto">${WZ.groups.map((g, gi) => {
        const its = g.roots.map(k => itemByKey(k, g.files)).filter(Boolean).slice(0, 8);
        return `<div class="panel" style="margin-bottom:10px;padding:10px 12px"><div style="font-weight:600;margin-bottom:4px">${g.roots.length ? plural(g.roots.length, "ítem repetido", "ítems repetidos") : plural(g.keys, "recurso repetido", "recursos repetidos")}<span class="muted" style="font-weight:400"> · ${Object.entries(g.types).map(([t, cnt]) => `${cnt} ${esc(TYPE_NAMES[t] || t)}`).join(", ")}</span></div>
         ${its.length ? `<div style="display:flex;gap:6px;margin:6px 0">${its.map(i => `<div class="th" title="${esc(i.short)}" style="width:44px;height:44px;border-radius:var(--radius-sm);overflow:hidden;background:var(--bg-elevated)">${itemThumb(i)}</div>`).join("")}</div>` : ""}
         ${g.files.map(p => `<label class="pick"><input type="radio" name="wg${gi}" data-wg="${gi}" value="${p}" ${WZ.choice[gi] === p ? "checked" : ""}><span class="f">Conservar la de ${esc(baseName(store.L.packages[p].rel))}</span><span class="sz">${isoDate(store.L.packages[p].modified)}</span></label>`).join("")}</div>`;
      }).join("")}</div>`;
    next = `Combinar ${plural(files.length, "archivo", "archivos")}`;
  }
  const dest = WZ.mode === "existing" && WZ.existing != null ? baseName(store.L.packages[WZ.existing].rel) : `${WZ.name.trim() || "…"}.package`;
  openModal(`<div class="modal-h"><h2>Combinar archivos</h2><div class="steps">${steps.map((s, i) => `<div class="step ${i === WZ.step ? "on" : i < WZ.step ? "done" : ""}">${i + 1}. ${s}</div>`).join("")}</div></div><div class="modal-b">${body}</div>
   <div class="modal-f"><span class="muted" style="font-size:.9rem">${plural(n, "archivo elegido", "archivos elegidos")}, ${fmt(total)}${WZ.step ? ` → ${esc(dest)}` : ""}</span><div class="r"><button class="btn" id="wzBack">${WZ.step ? "Atrás" : "Cancelar"}</button><button class="btn primary" data-write data-real id="wzNext" ${nextOk ? "" : 'data-off="1"'}>${next}</button></div></div>`, { wide: true, keep: !!focusSel, kind: "wizard" });
  const redraw = sel => { renderWZ(sel); if (sel) { const el = $(sel); if (el) { el.focus(); if (el.setSelectionRange && el.value != null) el.setSelectionRange(el.value.length, el.value.length); } } };
  $("#wzBack").onclick = () => { if (WZ.busy) return; if (WZ.step) { WZ.step--; renderWZ(); } else closeModal(); };
  $("#wzNext").onclick = wzNext;
  if ($("#wzQ")) $("#wzQ").oninput = debounce(e => { WZ.q = e.target.value; redraw("#wzQ"); }, 150);
  if ($("#wzScope")) $("#wzScope").onchange = e => { WZ.scope = e.target.value; renderWZ(); };
  if ($("#wzLoose")) $("#wzLoose").onclick = () => { wzCandidates().filter(x => !x.merged).forEach(x => WZ.picked.add(x.p)); renderWZ(); };
  if ($("#wzNone")) $("#wzNone").onclick = () => { WZ.picked.clear(); renderWZ(); };
  $$("[data-wp]").forEach(b => b.onchange = () => { const p = +b.dataset.wp; b.checked ? WZ.picked.add(p) : WZ.picked.delete(p); renderWZ("[data-wp='" + p + "']"); });
  $$("[name=wzMode]").forEach(r => r.onchange = () => { WZ.mode = r.value; if (WZ.mode === "existing" && WZ.existing == null) { const s = $("#wzExisting"); if (s) WZ.existing = +s.value; } if (WZ.mode === "new") WZ.existing = null; renderWZ(); });
  if ($("#wzName")) $("#wzName").oninput = debounce(e => { WZ.name = e.target.value; redraw("#wzName"); }, 200);
  if ($("#wzExisting")) $("#wzExisting").onchange = e => { WZ.existing = +e.target.value; renderWZ(); };
  $$("[data-wg]").forEach(r => r.onchange = () => { WZ.choice[+r.dataset.wg] = +r.value; });
}
async function wzNext() {
  const WZ = store.WZ;
  if (WZ.busy || blocked()) return;
  if (WZ.step === 0) { WZ.step = 1; renderWZ(); return; }
  if (WZ.step === 1) {
    WZ.step = 2; WZ.groups = null; renderWZ();
    try {
      const g = await TAURI.core.invoke("plan_merge", { files: wzFiles() });
      WZ.groups = g; WZ.choice = {};
      g.forEach((x, i) => { WZ.choice[i] = x.files.reduce((a, b) => store.L.packages[b].modified > store.L.packages[a].modified ? b : a); });
    } catch (e) { toast("No se pudieron leer los archivos: " + e); WZ.step = 1; }
    if (store.WZ && $("#backdrop").classList.contains("show")) renderWZ();
    return;
  }
  WZ.busy = true;
  const b = $("#wzNext"); b.disabled = true; b.textContent = "Combinando…"; $("#wzBack").disabled = true;
  const files = wzFiles(), winners = WZ.groups.map((g, i) => ({ files: g.files, winner: WZ.choice[i] }));
  try {
    const r = await TAURI.core.invoke("merge_files", { files, existing: WZ.mode === "existing" ? WZ.existing : null, folder: WZ.folder.split("/").slice(1).join("\\"), name: WZ.name, winners });
    WZ.busy = false; closeModal(); changed();
    const what = `combinar ${plural(files.length, "archivo", "archivos")} en ${baseName(r.rel)}`;
    pushUndo(what, async () => {
      try { await TAURI.core.invoke("undo_change", { restores: r.moved, created: r.created }); S.cacheDirty = true; await hooks.refreshFiles?.(touched(r)); }
      catch (e) { toast("No se pudo deshacer: " + e); }
    });
    await hooks.refreshFiles?.(touched(r));
    const m = [...D.merges.values()].find(x => x.rel === r.rel);
    if (m) hooks.openMerge?.(m.id);
    toast(`Listo: ${baseName(r.rel)} (${fmt(r.size)})${r.droppedDuplicates ? `, ${plural(r.droppedDuplicates, "copia repetida", "copias repetidas")} afuera` : ""}`, { undo: true });
  } catch (e) {
    WZ.busy = false;
    if (document.contains(b)) { b.disabled = false; b.textContent = `Combinar ${plural(files.length, "archivo", "archivos")}`; $("#wzBack").disabled = false; }
    toast("No se pudo combinar: " + e);
  }
}

/* ------------------------------ Resolver conflictos ------------------------------ */
export const confIndex = c => +c.id.slice(1);
export const bulkGroups = list => list.filter(c => c.items.length && c.packages.every(p => /^merged/i.test(pkgName(p))));
export function conflictTitle(c) {
  const t = Object.entries(c.types).sort((a, b) => b[1] - a[1]);
  if (c.items.length) return `${plural(c.items.length, "ítem repetido", "ítems repetidos")}`;
  return c.keys === 1 ? `1 recurso en común (${TYPE_NAMES[t[0][0]] || t[0][0]})` : `${c.keys.toLocaleString("es")} ${TYPE_NAMES[t[0][0]] || "recursos " + t[0][0]} en común`;
}
export function confirmResolveOne(c, keep) {
  if (blocked()) return;
  const losers = c.packages.filter(p => p !== keep), lost = c.items.filter(id => losers.includes(D.items.get(id)?.p)).length;
  openModal(`<div class="modal-h"><h2>¿Conservar la copia de ${esc(pkgName(keep))}?</h2><p>${lost ? `Se quitan ${plural(lost, "ítem repetido", "ítems repetidos")} y` : "Se quitan"} ${plural(c.keys, "clave", "claves")} de:</p></div>
   <div class="modal-b">${losers.map(p => `<div class="pick" style="cursor:default"><span class="f">${esc(pkgName(p))}</span><span class="sz">${fmt(store.L.packages[p].size)}</span></div>`).join("")}
   <p class="muted" style="font-size:.94rem;margin-top:10px">Si un archivo queda vacío, sale de Mods. Los originales se guardan en <span class="mono">Modshelf_Backups</span>.</p></div>
   <div class="modal-f"><span class="muted" style="font-size:.9rem">Podés deshacerlo con Ctrl+Z.</span><div class="r"><button class="btn" data-close>Cancelar</button><button class="btn primary" data-write data-real id="rsOk">Conservar y quitar de ${plural(losers.length, "archivo", "archivos")}</button></div></div>`);
  $("#rsOk").onclick = () => runResolve([{ conflict: confIndex(c), packages: c.packages, winner: keep }], `resolver conflicto en favor de ${pkgName(keep)}`, $("#rsOk"));
}
export function confirmResolveMany(groups) {
  if (blocked()) return;
  const newest = c => c.packages.reduce((a, b) => store.L.packages[b].modified > store.L.packages[a].modified ? b : a);
  const touchedPkgs = new Set(groups.flatMap(c => c.packages.filter(p => p !== newest(c)))), items = groups.reduce((a, c) => a + c.items.length, 0);
  openModal(`<div class="modal-h"><h2>Conservar el más nuevo en ${plural(groups.length, "conflicto entre merges", "conflictos entre merges")}</h2><p>En cada grupo se queda la copia del archivo con fecha más reciente; los demás pierden los ítems repetidos (${items.toLocaleString("es")} ítems en total, contando todas las copias). Se reescriben ${plural(touchedPkgs.size, "archivo", "archivos")}.</p></div>
   <div class="modal-b" style="max-height:44vh">${groups.slice(0, 40).map(c => `<div class="pick" style="cursor:default"><span class="f">${esc(conflictTitle(c))}</span><span class="sz">se queda ${esc(midTrim(pkgName(newest(c)), 30))}</span></div>`).join("")}${groups.length > 40 ? `<p class="muted" style="font-size:.9rem">y ${groups.length - 40} más</p>` : ""}
   <p class="muted" style="font-size:.94rem;margin-top:10px">Los conflictos que involucran mods sueltos (tuning, animaciones, CC que pisa otro a propósito) no se tocan: revisalos de a uno. Puede tardar unos minutos con merges grandes.</p></div>
   <div class="modal-f"><span class="muted" style="font-size:.9rem">Podés deshacerlo con Ctrl+Z.</span><div class="r"><button class="btn" data-close>Cancelar</button><button class="btn primary" data-write data-real id="rsAll">Resolver ${groups.length}</button></div></div>`, { wide: true });
  $("#rsAll").onclick = () => runResolve(groups.map(c => ({ conflict: confIndex(c), packages: c.packages, winner: newest(c) })), `resolver ${plural(groups.length, "conflicto", "conflictos")} entre merges`, $("#rsAll"));
}
async function runResolve(choices, what, btn) {
  if (store.RS_BUSY || blocked()) return;
  store.RS_BUSY = true; btn.disabled = true; const label = btn.textContent; btn.textContent = "Resolviendo…";
  try {
    const r = await TAURI.core.invoke("resolve_conflicts", { choices });
    store.RS_BUSY = false; closeModal(); changed();
    pushUndo(what, async () => {
      try { await TAURI.core.invoke("undo_change", { restores: r.moved, created: [] }); S.cacheDirty = true; await hooks.refreshFiles?.(touched(r)); }
      catch (e) { toast("No se pudo deshacer: " + e); }
    });
    await hooks.refreshFiles?.(touched(r));
    toast(`Listo: ${r.removedItems ? plural(r.removedItems, "ítem repetido quitado", "ítems repetidos quitados") + ", " : ""}${plural(r.moved.length, "archivo reescrito", "archivos reescritos")}${r.emptied.length ? `, ${plural(r.emptied.length, "quedó vacío", "quedaron vacíos")}` : ""}`, { undo: true });
  } catch (e) {
    store.RS_BUSY = false;
    if (document.contains(btn)) { btn.disabled = false; btn.textContent = label; }
    toast("No se pudo resolver: " + e);
  }
}

/* ------------------------------ Mover y extraer ------------------------------ */
async function runMove(m, its, args, what, btn) {
  if (blocked()) return;
  const label = btn.textContent; btn.disabled = true; btn.textContent = args.dest != null ? "Moviendo…" : "Extrayendo…"; store.RS_BUSY = true;
  try {
    const r = await TAURI.core.invoke("move_items", { p: m.p, roots: its.map(i => i.tgi), dest: args.dest ?? null, name: args.name ?? null });
    store.RS_BUSY = false; closeModal(); S.sel.clear(); S.active = null; changed();
    pushUndo(what, async () => {
      try { await TAURI.core.invoke("undo_change", { restores: r.moved, created: r.created }); S.cacheDirty = true; await hooks.refreshFiles?.(touched(r)); }
      catch (e) { toast("No se pudo deshacer: " + e); }
    });
    await hooks.refreshFiles?.(touched(r));
    toast(`${plural(r.items, "ítem", "ítems")} ${args.dest != null ? "movido" + (r.items === 1 ? "" : "s") + " a" : "extraído" + (r.items === 1 ? "" : "s") + " en"} ${baseName(r.destRel)}${r.alreadyThere ? ` (${plural(r.alreadyThere, "recurso ya estaba", "recursos ya estaban")})` : ""}${r.sourceEmptied ? `. ${m.name} quedó vacío y salió de Mods` : ""}`, { undo: true });
  } catch (e) {
    store.RS_BUSY = false;
    if (document.contains(btn)) { btn.disabled = false; btn.textContent = label; }
    toast("No se pudo: " + e);
  }
}
export function openMove(ids = hooks.selectedIds?.() || [], from = S.loc.id, to = null) {
  if (blocked()) return;
  const m = D.merges.get(from); if (!m) return;
  ids = ids.filter(id => D.items.get(id)?.merge === from);
  if (!ids.length) return;
  const its = ids.map(id => D.items.get(id)), sz = its.reduce((a, b) => a + b.size, 0);
  const opts = [...D.merges.values()].filter(x => x.id !== from && !x.error).sort((a, b) => (a.folder === m.folder ? 0 : 1) - (b.folder === m.folder ? 0 : 1) || a.rel.localeCompare(b.rel, "es", { numeric: true }));
  openModal(`<div class="modal-h"><h2>Mover ${plural(its.length, "ítem", "ítems")} a otro archivo</h2><p>Salen de ${esc(m.name)} con sus mallas y texturas (${fmt(sz)}). Lo que comparten con ítems que se quedan, se copia.</p></div>
   <div class="modal-b"><input class="input" id="mvQ" placeholder="Buscar archivo" style="width:100%;margin-bottom:8px">
    <div id="mvList" style="max-height:44vh;overflow:auto">${opts.map(x => `<label class="pick" data-n="${esc(x.rel.toLowerCase())}"><input type="radio" name="mv" value="${x.id}" ${x.id === to ? "checked" : ""}><span class="f" title="${esc(x.rel)}">${esc(x.name)}${x.folder !== m.folder ? ` <span class="muted">· ${esc(x.folder.replace(/^Mods\/?/, ""))}</span>` : ""}</span>${x.merged ? '<span class="tag purple">Merge</span>' : ""}<span class="sz">${fmt(x.size)}</span></label>`).join("")}</div></div>
   <div class="modal-f"><span class="muted" style="font-size:.9rem">Los dos archivos se guardan en Modshelf_Backups. Ctrl+Z lo deshace.</span><div class="r"><button class="btn" data-close>Cancelar</button><button class="btn primary" data-write data-real id="mvOk" ${to ? "" : 'data-off="1"'}>Mover</button></div></div>`, { wide: true });
  if (to) $(`#mvList input[value="${to}"]`)?.scrollIntoView({ block: "center" });
  $("#mvQ").oninput = debounce(e => { const q = e.target.value.toLowerCase(); $$("#mvList .pick").forEach(p => p.style.display = p.dataset.n.includes(q) ? "" : "none"); }, 120);
  $$("#mvList input").forEach(r => r.onchange = () => { $("#mvOk").dataset.off = "0"; applyGuards($("#modal")); });
  $("#mvOk").onclick = () => { const dest = D.merges.get($("#mvList input:checked")?.value); if (!dest) return; runMove(m, its, { dest: dest.p }, `mover ${plural(its.length, "ítem", "ítems")} a ${dest.name}`, $("#mvOk")); };
}
export function openExtract() {
  if (blocked()) return;
  const ids = hooks.selectedIds?.() || [];
  if (!ids.length) return;
  const m = D.merges.get(S.loc.id), its = ids.map(id => D.items.get(id)), sz = its.reduce((a, b) => a + b.size, 0);
  const base = (ids.length === 1 ? its[0].short : `Extraidos_${m.name.replace(/\.package$/i, "")}`).replace(/[<>:"/\\|?*]/g, "_");
  openModal(`<div class="modal-h"><h2>Extraer ${plural(its.length, "ítem", "ítems")} a un .package suelto</h2><p>Salen de ${esc(m.name)} a un archivo nuevo en la misma carpeta (${fmt(sz)}). Sirve para abrirlos en Sims 4 Studio o para aislar CC que da problemas.</p></div>
   <div class="modal-b"><label class="muted" style="font-size:.9rem" for="exName">Nombre</label><div style="display:flex;align-items:center;gap:6px;margin-top:4px"><input class="input" id="exName" value="${esc(base)}" style="flex:1"><span class="muted" style="font-size:.9rem">.package</span></div>
    <p class="muted" style="font-size:.9rem;margin-top:8px">En ${esc(m.folder)}. El juego lo sigue cargando como cualquier otro archivo de Mods.</p></div>
   <div class="modal-f"><span class="muted" style="font-size:.9rem">Ctrl+Z lo deshace.</span><div class="r"><button class="btn" data-close>Cancelar</button><button class="btn primary" data-write data-real id="exOk">Extraer</button></div></div>`);
  $("#exOk").onclick = () => {
    const n = $("#exName").value.trim();
    if (!n) { toast("Poné un nombre para el archivo nuevo."); return; }
    runMove(m, its, { name: n }, `extraer ${plural(its.length, "ítem", "ítems")} de ${m.name}`, $("#exOk"));
  };
}

/* ------------------------------ Arrastrar ítems con punteros ------------------------------ */
export const PD = { st: null, suppress: false };
export function pdStart(e) {
  if (!TAURI || e.button !== 0) return;
  const el = e.target.closest("[data-id]");
  if (!el || e.target.closest("[data-chk]")) return;
  PD.st = { x: e.clientX, y: e.clientY, id: el.dataset.id, on: false };
}
const pdTarget = e => document.elementFromPoint(e.clientX, e.clientY)?.closest?.("#tree .tn.merge");
export function wirePointerDrag() {
  addEventListener("pointermove", e => {
    const st = PD.st; if (!st) return;
    if (!st.on) {
      if (Math.hypot(e.clientX - st.x, e.clientY - st.y) < 8) return;
      if (S.gameOpen) { PD.st = null; blocked(); return; }
      if (!S.sel.has(st.id)) { S.sel = new Set([st.id]); S.active = st.id; hooks.paintSel?.(); hooks.renderInsp?.(); }
      st.on = true; st.ids = [...S.sel]; st.from = S.loc.id;
      st.g = document.createElement("div"); st.g.className = "drag-ghost"; st.g.style.pointerEvents = "none"; st.g.style.zIndex = "90";
      st.g.textContent = plural(st.ids.length, "ítem", "ítems"); document.body.appendChild(st.g); document.body.style.userSelect = "none";
    }
    st.g.style.left = (e.clientX + 14) + "px"; st.g.style.top = (e.clientY + 10) + "px";
    const t = pdTarget(e);
    $$("#tree .drop").forEach(x => x !== t && x.classList.remove("drop"));
    if (t && t.dataset.merge !== st.from) t.classList.add("drop");
  });
  addEventListener("pointerup", e => {
    const st = PD.st; PD.st = null;
    if (!st || !st.on) return;
    st.g.remove(); document.body.style.userSelect = ""; $$("#tree .drop").forEach(x => x.classList.remove("drop"));
    PD.suppress = true; setTimeout(() => PD.suppress = false, 0);
    const t = pdTarget(e);
    if (t && t.dataset.merge !== st.from) openMove(st.ids, st.from, t.dataset.merge);
  });
}
