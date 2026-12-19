/* ============================== Activar / desactivar, perfiles y copias exactas ============================== */
import { $, $$, TAURI, S, esc, fmt, plural, toast, pushUndo, blocked, changed, hooks } from "./state.js";
import { openModal, closeModal } from "./modals.js";

const base = r => r.split("\\").pop();
const lib = lib => { hooks.showLibrary?.(lib); };

/* ------------------------------ Desactivar / activar ------------------------------ */
/** Desactiva (on=false) o activa (on=true) archivos, con deshacer. */
export async function setEnabled(rels, on, label) {
  if (blocked() || !rels.length) return false;
  try {
    lib(await TAURI.core.invoke("set_mods_enabled", { rels, on }));
    changed();
    const what = label || `${on ? "activar" : "desactivar"} ${rels.length === 1 ? base(rels[0]) : plural(rels.length, "archivo", "archivos")}`;
    pushUndo(what, async () => {
      try { lib(await TAURI.core.invoke("set_mods_enabled", { rels, on: !on })); }
      catch (e) { toast("No se pudo deshacer: " + e); }
    });
    toast(on ? `Activado: ${rels.length === 1 ? base(rels[0]) : plural(rels.length, "archivo", "archivos")}` : `Desactivado: ${rels.length === 1 ? base(rels[0]) : plural(rels.length, "archivo", "archivos")}. El juego no lo va a cargar.`, { undo: true });
    return true;
  } catch (e) { toast((on ? "No se pudo activar: " : "No se pudo desactivar: ") + e); return false; }
}

/** Confirmación antes de desactivar el archivo de una prenda (puede traer más ítems). */
export function confirmDisable(rel, items) {
  openModal(`<div class="modal-h"><h2>Desactivar ${esc(base(rel))}</h2></div><div class="modal-b">
    <p>El juego deja de cargar este archivo${items > 1 ? ` y las <b>${items.toLocaleString("es")}</b> prendas u objetos que trae` : ""}. No se borra: queda guardado en <span class="mono">Modshelf_Desactivados</span>, junto a Mods, y lo volvés a activar cuando quieras desde «Mods desactivados».</p></div>
    <div class="modal-f"><button class="btn" data-close>Cancelar</button><button class="btn primary" id="offGo" data-write data-real>Desactivar</button></div>`);
  $("#offGo").onclick = async () => { closeModal(); await setEnabled([rel], false); };
}

export async function openDisabled() {
  let list = [];
  try { list = await TAURI.core.invoke("list_disabled"); } catch (e) { toast("No se pudo leer: " + e); return; }
  const sel = new Set();
  const draw = () => {
    openModal(`<div class="modal-h"><h2>Mods desactivados</h2></div><div class="modal-b">
      ${list.length ? `<p class="muted">El juego no carga estos archivos. Elegí cuáles volver a activar.</p>
      <div class="off-list">${list.map((d, i) => `<label class="off-row"><input type="checkbox" data-off="${i}" ${sel.has(i) ? "checked" : ""}><span class="mono" title="${esc(d.rel)}">${esc(d.rel)}</span><span class="muted">${fmt(d.size)}</span></label>`).join("")}</div>`
      : `<p><b>No hay mods desactivados.</b></p><p class="muted">Desde el detalle de una prenda podés desactivar su archivo sin borrarlo.</p>`}</div>
      <div class="modal-f"><button class="btn" data-close>Cerrar</button>${list.length ? `<div style="display:flex;gap:8px"><button class="btn" id="offAll">${sel.size === list.length ? "Ninguno" : "Todos"}</button><button class="btn primary" id="onGo" data-write data-real data-off="${sel.size ? 0 : 1}">Activar ${sel.size ? plural(sel.size, "archivo", "archivos") : ""}</button></div>` : ""}</div>`, { wide: true, keep: true });
    $$("[data-off]").forEach(c => c.onchange = () => { c.checked ? sel.add(+c.dataset.off) : sel.delete(+c.dataset.off); draw(); });
    const all = $("#offAll"); if (all) all.onclick = () => { if (sel.size === list.length) sel.clear(); else list.forEach((_, i) => sel.add(i)); draw(); };
    const go = $("#onGo"); if (go) go.onclick = async () => { const rels = [...sel].map(i => list[i].rel); closeModal(); await setEnabled(rels, true); hooks.renderView?.(true); };
  };
  draw();
}

/* ------------------------------ Perfiles ------------------------------ */
export async function openProfiles() {
  let ps;
  try { ps = await TAURI.core.invoke("list_profiles"); } catch (e) { toast("No se pudieron leer los perfiles: " + e); return; }
  const draw = () => {
    openModal(`<div class="modal-h"><h2>Perfiles</h2></div><div class="modal-b">
      <p class="muted">Un perfil recuerda qué mods tenés desactivados. Por ejemplo, «Partida tranquila» sin mods de juego y «Todo» con todo activo. Cambiar de perfil activa y desactiva archivos sin borrar nada.</p>
      ${ps.list.length ? `<div class="prof-list">${ps.list.map((p, i) => `<div class="prof-row${ps.active === p.name ? " on" : ""}"><div><b>${esc(p.name)}</b>${ps.active === p.name ? ' <span class="tag green">En uso</span>' : ""}<div class="muted">${p.disabled.length ? plural(p.disabled.length, "archivo desactivado", "archivos desactivados") : "Todo activo"}</div></div>
        <div class="prof-act"><button class="btn sm" data-pupd="${i}" title="Guardar en este perfil lo que tenés desactivado ahora">Actualizar</button><button class="btn sm${ps.active === p.name ? "" : " primary"}" data-puse="${i}" data-write data-real>Usar</button><button class="btn sm ghost" data-pdel="${i}" aria-label="Borrar el perfil ${esc(p.name)}">Borrar</button></div></div>`).join("")}</div>` : '<p><b>Todavía no tenés perfiles.</b></p>'}
      <div class="prof-new"><input class="input" id="pName" maxlength="40" placeholder="Nombre del perfil nuevo" aria-label="Nombre del perfil nuevo"><button class="btn" id="pSave">Guardar el estado actual</button></div></div>
      <div class="modal-f"><button class="btn" data-close>Cerrar</button></div>`, { keep: true });
    const save = async name => { try { ps = await TAURI.core.invoke("save_profile", { name }); toast(`Perfil «${name}» guardado`); draw(); } catch (e) { toast(String(e)); } };
    $("#pSave").onclick = () => save($("#pName").value);
    $("#pName").onkeydown = e => { if (e.key === "Enter") save($("#pName").value); };
    $$("[data-pupd]").forEach(b => b.onclick = () => save(ps.list[+b.dataset.pupd].name));
    $$("[data-pdel]").forEach(b => b.onclick = async () => { try { ps = await TAURI.core.invoke("delete_profile", { name: ps.list[+b.dataset.pdel].name }); draw(); } catch (e) { toast(String(e)); } });
    $$("[data-puse]").forEach(b => b.onclick = async () => {
      if (blocked()) return;
      const name = ps.list[+b.dataset.puse].name;
      b.disabled = true; b.textContent = "Cambiando…";
      try {
        const r = await TAURI.core.invoke("apply_profile", { name });
        lib(r.library); changed();
        pushUndo(`usar el perfil ${name}`, async () => {
          try {
            if (r.disabled.length) lib(await TAURI.core.invoke("set_mods_enabled", { rels: r.disabled, on: true }));
            if (r.enabled.length) lib(await TAURI.core.invoke("set_mods_enabled", { rels: r.enabled, on: false }));
          } catch (e) { toast("No se pudo deshacer: " + e); }
        });
        ps = await TAURI.core.invoke("list_profiles");
        draw();
        toast(`Perfil «${name}»: ${plural(r.enabled.length, "activado", "activados")}, ${plural(r.disabled.length, "desactivado", "desactivados")}${r.missing ? ` (${plural(r.missing, "archivo ya no existe", "archivos ya no existen")})` : ""}`, { undo: true });
      } catch (e) { toast("No se pudo cambiar de perfil: " + e); draw(); }
    });
  };
  draw();
}

/* ------------------------------ Copias exactas (arreglo en lote) ------------------------------ */
export async function openDuplicates() {
  openModal(`<div class="modal-h"><h2>Archivos duplicados exactos</h2></div><div class="modal-b"><p class="muted">Comparando el contenido de los archivos del mismo tamaño…</p></div><div class="modal-f"><button class="btn" data-close>Cancelar</button></div>`);
  let groups;
  try { groups = await TAURI.core.invoke("find_exact_duplicates"); } catch (e) { toast("No se pudo revisar: " + e); closeModal(); return; }
  if ($("#modal")?.querySelector("h2")?.textContent !== "Archivos duplicados exactos") return;
  const extra = groups.reduce((a, g) => a + g.length - 1, 0);
  openModal(`<div class="modal-h"><h2>Archivos duplicados exactos</h2></div><div class="modal-b">
    ${groups.length ? `<p>Encontramos <b>${plural(extra, "copia idéntica", "copias idénticas")}</b> byte a byte a otro archivo. El juego carga las dos y no gana nada: sacar las de más libera espacio.</p>
    <div class="org-sample">${groups.slice(0, 100).map(g => `<div><b class="mono">${esc(g[0])}</b></div>${g.slice(1).map(r => `<div class="mono muted">&nbsp;&nbsp;sale: ${esc(r)}</div>`).join("")}`).join("")}</div>
    <p class="org-note">Se queda el de ruta más corta de cada grupo. Las copias van a Modshelf_Backups y se pueden devolver desde el Historial.</p>`
    : "<p><b>No hay archivos duplicados exactos.</b></p>"}</div>
    <div class="modal-f"><button class="btn" data-close>Cerrar</button>${groups.length ? `<button class="btn primary" id="dupGo" data-write data-real>Sacar ${plural(extra, "copia", "copias")}</button>` : ""}</div>`, { wide: true });
  const go = $("#dupGo");
  if (go) go.onclick = async () => {
    if (blocked()) return;
    go.disabled = true; go.textContent = "Sacando…";
    try {
      const r = await TAURI.core.invoke("remove_exact_duplicates");
      closeModal(); lib(r.library); changed();
      pushUndo(`sacar ${plural(r.moved.length, "copia exacta", "copias exactas")}`, async () => {
        try { await TAURI.core.invoke("undo_change", { restores: r.moved, created: [] }); await hooks.refreshFiles?.(r.moved.map(m => m[0])); }
        catch (e) { toast("No se pudo deshacer: " + e); }
      });
      toast(`Listo: ${plural(r.moved.length, "copia sacada", "copias sacadas")}`, { undo: true });
    } catch (e) { toast("No se pudo: " + e); go.disabled = false; go.textContent = "Reintentar"; }
  };
}
