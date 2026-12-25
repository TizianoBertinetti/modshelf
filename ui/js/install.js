/* ============================== Instalar mods ============================== */
import {
  $, $$, TAURI, D, S, store,
  fmt, esc, plural, debounce, dirOf, touched, recorded, toast, blocked, applyGuards, changed, hooks,
} from "./state.js";
import { openMerge, openFolder } from "./explorer.js";

const fdepth = f => f.split(/[\\/]/).filter(Boolean).length;

async function pickInstall(dir) {
  try {
    const r = await TAURI.dialog.open(dir ? { directory: true, multiple: true, title: "Elegí carpetas con mods" } : { multiple: true, title: "Elegí mods para instalar", filters: [{ name: "Mods", extensions: ["zip", "rar", "7z", "package", "ts4script"] }] });
    const paths = Array.isArray(r) ? r : r ? [r] : [];
    if (paths.length) startInstallReal(paths);
  } catch (e) { toast("No se pudo abrir el selector: " + e); }
}
export async function startInstallReal(paths) {
  // La carpeta temporal es una sola: otra preparación borraría la que está en curso
  if (store.IN?.loading || store.IN?.busy) { toast("Esperá a que termine la instalación en curso."); return; }
  store.IN = { loading: true, count: paths.length };
  hooks.go?.("install");
  try {
    const plan = await TAURI.core.invoke("prepare_install", { paths });
    store.IN = { ...plan, choice: Object.fromEntries(plan.rows.map(r => [r.id, { on: !r.broken, folder: r.folder, onExisting: r.update ? "replace" : "keepBoth" }])), busy: false };
  } catch (e) { store.IN = null; toast("No se pudo preparar: " + e); }
  if (S.view === "install") hooks.renderView?.(true);
}
export function renderInstall(focusSel) {
  const v = $("#view"), IN = store.IN, L = store.L;
  if (!IN) {
    v.innerHTML = `<div class="page"><h1>Instalar mods</h1><p class="sub">Antes de copiar nada vas a ver qué trae y dónde va cada archivo.</p><div class="dropzone" style="margin-top:18px"><svg width="48" height="48" viewBox="0 0 16 16" fill="none" stroke="var(--accent)" stroke-width="1"><path d="M8 2v8M4.5 6.5L8 10l3.5-3.5M2.5 13.5h11"/></svg><h3>Soltá .zip, .rar, .7z, .package, .ts4script o carpetas en cualquier parte de la ventana</h3><p>Si un archivo ya está en Mods, se actualiza en el mismo lugar. Los scripts van a una carpeta de profundidad como máximo, que es lo que el juego acepta.</p><div style="display:flex;gap:8px;justify-content:center;margin-top:14px"><button class="btn primary" id="pickF">Elegir archivos</button><button class="btn" id="pickD">Elegir carpeta</button><button class="btn" id="toCat">Buscar mods para bajar</button></div></div></div>`;
    $("#pickF").onclick = () => pickInstall(false);
    $("#pickD").onclick = () => pickInstall(true);
    $("#toCat").onclick = () => hooks.go?.("catalog");
    return;
  }
  if (IN.loading) {
    v.innerHTML = `<div class="page"><h1>Instalar mods</h1><div class="empty" style="padding:50px"><h3>Preparando ${plural(IN.count, "archivo", "archivos")}…</h3><p>Se descomprime en una carpeta temporal fuera de Mods y se mira qué trae cada .package.</p></div></div>`;
    return;
  }
  const rows = IN.rows, ch = IN.choice, on = rows.filter(r => ch[r.id].on);
  const bad = on.filter(r => r.kind === "script" && fdepth(ch[r.id].folder) > L.scriptMaxDepth), updates = on.filter(r => r.update).length;
  const total = on.reduce((a, r) => a + r.size, 0);
  v.innerHTML = `<div class="page"><div style="display:flex;justify-content:space-between;align-items:flex-end;gap:12px;flex-wrap:wrap"><div><h1>Instalar ${plural(rows.length, "archivo", "archivos")}</h1><p class="sub">Revisá el destino de cada uno. ${updates ? `${plural(updates, "es una actualización", "son actualizaciones")}: lo que estaba va a la copia de seguridad.` : ""}</p></div><button class="btn" id="cancelInst">Cancelar</button></div>
   ${bad.length ? `<div class="alert" style="margin-top:14px"><span>${plural(bad.length, "script está", "scripts están")} a más de ${L.scriptMaxDepth} carpeta de profundidad dentro de Mods. El juego no los carga así.</span><button class="btn sm" id="fixDepth">Corregir</button></div>` : ""}
   ${rows.length ? `<div class="panel" style="margin-top:14px;overflow-x:auto"><table><thead><tr><th style="width:30px"></th><th>Archivo</th><th>Qué es</th><th style="min-width:300px">Destino</th></tr></thead><tbody>${rows.map(r => {
     const c = ch[r.id], deep = r.kind === "script" && fdepth(c.folder) > L.scriptMaxDepth;
     return `<tr>
      <td><input type="checkbox" data-on="${r.id}" ${c.on ? "checked" : ""} aria-label="Instalar ${esc(r.name)}" style="accent-color:var(--accent)"></td>
      <td><div class="mono" style="font-size:.9rem;word-break:break-all">${esc(r.name)}</div><div class="muted" style="font-size:.85rem">${esc(r.source)}${r.inner !== r.name ? " › " + esc(r.inner) : ""} · ${fmt(r.size)}</div></td>
      <td>${r.kind === "script" ? '<span class="tag blue">Script</span>' : '<span class="tag purple">Package</span>'}${r.update ? ' <span class="tag green">Actualización</span>' : ""}${r.broken ? ' <span class="tag red">Dañado</span>' : ""}<div class="muted" style="font-size:.85rem;margin-top:3px">${r.items ? `${plural(r.items, "ítem", "ítems")}${r.category ? " · " + esc(r.category) : ""}` : r.broken ? "No se puede leer: volvé a bajarlo" : r.kind === "package" ? "Sin ítems de CC (tuning u otros)" : ""}</div></td>
      <td><div style="display:flex;gap:6px;align-items:center"><span class="muted" style="font-size:.9rem">Mods\\</span><input class="input" list="instFolders" data-dest="${r.id}" value="${esc(c.raw ?? c.folder)}" placeholder="(directo en Mods)" style="flex:1;min-width:200px" ${c.on ? "" : "disabled"}></div>
       ${r.update ? `<select class="select" data-ex="${r.id}" style="margin-top:6px;min-width:220px" ${c.on ? "" : "disabled"}><option value="replace" ${c.onExisting === "replace" ? "selected" : ""}>Reemplazar el que está</option><option value="keepBoth" ${c.onExisting === "keepBoth" ? "selected" : ""}>Dejar los dos</option><option value="skip" ${c.onExisting === "skip" ? "selected" : ""}>No instalar este</option></select>` : ""}
       <div class="${deep ? "depth-bad" : "muted"}" style="font-size:.85rem;margin-top:3px">${deep ? `Profundidad ${fdepth(c.folder)}: tiene que ser ${L.scriptMaxDepth} como máximo` : esc(c.folder === r.folder ? r.reason : "Elegido por vos")}</div></td></tr>`;
   }).join("")}</tbody></table>
    <datalist id="instFolders">${IN.folders.map(f => `<option value="${esc(f)}">`).join("")}</datalist></div>` : `<div class="empty" style="padding:40px"><h3>No hay nada para instalar</h3><p>No se encontraron .package ni .ts4script.</p></div>`}
   ${IN.ignored.length ? `<details style="margin-top:10px"><summary class="muted" style="cursor:pointer;font-size:.94rem">${plural(IN.ignored.length, "archivo no se instala", "archivos no se instalan")} (leeme, imágenes…)</summary><div class="mono muted" style="font-size:.88rem;line-height:1.7;margin-top:6px">${IN.ignored.map(esc).join("<br>")}</div></details>` : ""}
   <div style="display:flex;gap:10px;align-items:center;margin-top:12px"><button class="btn primary" data-write data-real id="doInstall" ${bad.length || !on.length ? 'data-off="1"' : ""}>Instalar ${plural(on.length, "archivo", "archivos")}</button><span class="muted" style="font-size:.9rem">${fmt(total)}. Lo que se reemplace queda en Modshelf_Backups; Ctrl+Z lo deshace.</span></div></div>`;
  applyGuards(v);
  const rer = (sel, pos) => { renderInstall(sel); const el = sel && $(sel); if (el) { el.focus(); if (pos != null) el.setSelectionRange(pos, pos); } };
  $("#cancelInst").onclick = () => { store.IN = null; TAURI.core.invoke("discard_install").catch(() => {}); renderInstall(); };
  $$("[data-on]", v).forEach(c => c.onchange = () => { ch[+c.dataset.on].on = c.checked; rer(`[data-on="${c.dataset.on}"]`); });
  $$("[data-dest]", v).forEach(i => {
    const c = ch[+i.dataset.dest];
    const save = () => { c.raw = i.value; c.folder = i.value.trim().replace(/\//g, "\\").replace(/^Mods(\\|$)/i, "").replace(/^\\+|\\+$/g, ""); };
    const redraw = debounce(() => { if (document.activeElement === i) rer(`[data-dest="${i.dataset.dest}"]`, i.selectionStart); }, 350);
    i.oninput = () => { save(); redraw(); };
    // Al salir del campo se muestra la ruta ya prolija, sin redibujar: se perdería el clic en «Instalar»
    i.onchange = () => { save(); delete c.raw; i.value = c.folder; };
  });
  $$("[data-ex]", v).forEach(s => s.onchange = () => { ch[+s.dataset.ex].onExisting = s.value; });
  if ($("#fixDepth")) $("#fixDepth").onclick = () => {
    rows.forEach(r => { const c = ch[r.id]; if (r.kind === "script" && fdepth(c.folder) > L.scriptMaxDepth) c.folder = c.folder.split("\\").filter(Boolean).slice(0, L.scriptMaxDepth).join("\\"); });
    rer();
    toast("Los scripts quedaron a una carpeta de profundidad");
  };
  if ($("#doInstall")) $("#doInstall").onclick = doInstallReal;
  if (focusSel) $(focusSel)?.focus();
}
async function doInstallReal() {
  const IN = store.IN;
  if (blocked() || IN.busy) return;
  const b = $("#doInstall"); IN.busy = true; b.disabled = true; b.textContent = "Instalando…";
  const choices = IN.rows.filter(r => IN.choice[r.id].on).map(r => ({ id: r.id, folder: IN.choice[r.id].folder, name: r.name, onExisting: IN.choice[r.id].onExisting }));
  let installed = false;
  try {
    const r = await TAURI.core.invoke("run_install", { choices });
    installed = true;
    store.IN = null; changed();
    // Si no se instaló nada (todo salteado) no hay cambio que anotar.
    const canUndo = r.created.length || r.moved.length ? await recorded() : false;
    await hooks.refreshFiles?.(touched(r));
    const first = r.created[0];
    if (first) {
      const m = [...D.merges.values()].find(x => x.rel === first);
      if (m) openMerge(m.id); else openFolder(dirOf(first));
    } else hooks.go?.("explorer");
    toast(`Listo: ${plural(r.created.length, "archivo instalado", "archivos instalados")} (${fmt(r.bytes)})${r.moved.length ? `, ${plural(r.moved.length, "actualizado", "actualizados")}` : ""}${r.skipped ? `, ${r.skipped} sin instalar` : ""}`, { undo: canUndo });
  } catch (e) {
    if (installed) return toast("Se instaló, pero no se pudo actualizar la lista: " + e);
    IN.busy = false;
    if (document.contains(b)) { b.disabled = false; b.textContent = "Instalar"; }
    toast("No se pudo instalar: " + e);
  }
}

let DROP_WIRED = false;
export function wireNativeDrop(onFirstTick) {
  if (!TAURI || DROP_WIRED) return;
  DROP_WIRED = true;
  if (onFirstTick) setTimeout(onFirstTick, 3000);
  const g = $("#gdrop");
  TAURI.event.listen("tauri://drag-enter", () => g.classList.add("show"));
  TAURI.event.listen("tauri://drag-leave", () => g.classList.remove("show"));
  TAURI.event.listen("tauri://drag-drop", e => { g.classList.remove("show"); const p = e.payload?.paths || []; if (p.length) startInstallReal(p); });
}
