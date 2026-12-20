/* ============================== Activar / desactivar, perfiles y copias exactas ============================== */
import { $, $$, TAURI, S, D, store, esc, fmt, plural, toast, pushUndo, blocked, changed, hooks, itemThumb } from "./state.js";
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

/* ------------------------------ Prendas sin su malla ------------------------------ */
/** Pack de EA en el nombre interno (EP01, GP06, SP12…): el recolor necesita ese pack. */
const packOf = n => (/(?:EP|GP|SP|FP)\d{2}(?!\d)/.exec(n || "") || [])[0] || "";
export async function openNoMesh() {
  const T = "Prendas que no se ven";
  openModal(`<div class="modal-h"><h2>${T}</h2></div><div class="modal-b"><p class="muted">Revisando qué malla usa cada prenda y si está en tu carpeta Mods o en el juego. Puede tardar un par de minutos…</p></div><div class="modal-f"><button class="btn" data-close>Cancelar</button></div>`);
  let r;
  try { r = await TAURI.core.invoke("missing_meshes"); } catch (e) { toast("No se pudo revisar: " + e); closeModal(); return; }
  if ($("#modal")?.querySelector("h2")?.textContent !== T) return;
  const byKey = new Map(); D.items.forEach(i => byKey.set(i.p + "|" + i.tgi, i));
  const files = new Map();
  r.forEach(x => {
    const it = byKey.get(x.p + "|" + x.key); if (!it) return;
    if (!files.has(x.p)) files.set(x.p, []);
    files.get(x.p).push(it);
  });
  const L = store.L, list = [...files.entries()].map(([p, its]) => ({ rel: L.packages[p].rel, its, pack: packOf(its[0].name) }));
  const n = list.reduce((a, f) => a + f.its.length, 0);
  openModal(`<div class="modal-h"><h2>${T}</h2></div><div class="modal-b">
    ${list.length ? `<p>Encontramos <b>${plural(n, "prenda", "prendas")}</b> en ${plural(list.length, "archivo", "archivos")} cuya forma (la malla) no está ni en tu carpeta Mods ni en el juego. En el juego se ven <b>invisibles</b> o no aparecen.</p>
    <p class="muted">Suele pasar con los <b>recolores</b>: necesitan la prenda original de otro creador, o un pack de EA que no tenés instalado.</p>
    <div class="nm-list">${list.map((f, k) => `<label class="nm-file"><input type="checkbox" class="org-opt" data-nm="${k}" checked>
      <span class="nm-th">${f.its.slice(0, 3).map(i => `<span class="th">${itemThumb(i)}</span>`).join("")}</span>
      <span class="nm-txt"><b>${esc(f.its[0].short)}</b>${f.its.length > 1 ? ` <span class="muted">y ${plural(f.its.length - 1, "prenda más", "prendas más")}</span>` : ""}
      <span class="muted">${f.pack ? `Puede necesitar el pack <b>${f.pack}</b> o una prenda de otro creador.` : `Falta la prenda original${f.its[0].creator && f.its[0].creator !== "Sin identificar" ? `; buscala en la página de <b>${esc(f.its[0].creator)}</b>` : ""}.`}</span>
      <span class="mono muted adv">${esc(f.rel)}</span></span></label>`).join("")}</div>
    <p class="org-note">Desactivar no borra nada: el juego deja de cargarlos y los volvés a activar desde Herramientas → Mods desactivados. Si un archivo trae otras prendas que sí se ven, también se desactivan.</p>`
    : "<p><b>Todas tus prendas tienen su malla.</b> No hay recolores huérfanos.</p>"}</div>
    <div class="modal-f"><button class="btn" data-close>Cerrar</button>${list.length ? `<button class="btn primary" id="nmGo" data-write data-real>Desactivar los elegidos</button>` : ""}</div>`, { wide: true });
  const go = $("#nmGo");
  if (go) go.onclick = async () => {
    const rels = $$("[data-nm]").filter(c => c.checked).map(c => list[+c.dataset.nm].rel);
    if (!rels.length) { toast("Elegí al menos un archivo."); return; }
    if (await setEnabled(rels, false, `desactivar ${plural(rels.length, "archivo sin malla", "archivos sin malla")}`)) closeModal();
  };
}

/* ------------------------------ Asistente 50/50 ------------------------------ */
const ffBar = st => { const n = st.step - 1 + st.stepsLeft; return `<div class="ff-steps" aria-hidden="true">${Array.from({ length: n }, (_, i) => `<i class="${i < st.step ? "on" : ""}"></i>`).join("")}</div>`; };

function ffStep(st) {
  const n = st.step - 1 + st.stepsLeft;
  openModal(`<div class="modal-h"><h2>${st.confirm ? "Última prueba" : `Prueba ${st.step} de unas ${n}`}</h2></div><div class="modal-b">
    ${ffBar(st)}
    <p class="ff-big">Abrí Los Sims 4 y fijate si el problema sigue.</p>
    <div class="ff-box">${st.confirm
      ? `Ahora solo está desactivado el sospechoso: <b class="mono">${esc(base(st.suspect[0]))}</b>${st.suspect.length > 1 ? ` y ${plural(st.suspect.length - 1, "archivo más", "archivos más")}` : ""}. Si el problema ya no pasa, es este.`
      : `Desactivamos <b>${plural(st.off, "archivo", "archivos")}</b> para esta prueba. Quedan <b>${st.left.toLocaleString("es")}</b> sospechosos de ${st.total.toLocaleString("es")}.`}</div>
    <p class="muted">Cuando termines, <b>cerrá el juego</b> y contestá:</p>
    <div class="ff-ans"><button class="btn" id="ffYes" data-write data-real>Sí, sigue el problema</button><button class="btn" id="ffNo" data-write data-real>No, ya no pasa</button></div></div>
    <div class="modal-f"><button class="btn ghost" id="ffStop" data-write data-real>Terminar y dejar todo como estaba</button><button class="btn" data-close>Seguir después</button></div>`, { keep: true });
  const busy = t => $$(".modal button").forEach(b => { b.disabled = true; if (b === t) b.textContent = "Moviendo archivos…"; });
  const answer = async (broken, b) => {
    if (blocked()) return;
    busy(b);
    try {
      const r = await TAURI.core.invoke("bisect_answer", { broken });
      lib(r.library); changed();
      if (r.status) ffStep(r.status); else ffDone(r.found);
    } catch (e) { toast("No se pudo: " + e); ffStep(st); }
  };
  $("#ffYes").onclick = e => answer(true, e.currentTarget);
  $("#ffNo").onclick = e => answer(false, e.currentTarget);
  $("#ffStop").onclick = async e => {
    if (blocked()) return;
    busy(e.currentTarget);
    try { lib(await TAURI.core.invoke("bisect_stop")); changed(); closeModal(); toast("Listo: todo quedó como estaba antes de buscar"); }
    catch (err) { toast("No se pudo: " + err); ffStep(st); }
  };
}

function ffDone(found) {
  if (!found.length) {
    openModal(`<div class="modal-h"><h2>No parece ser un mod</h2></div><div class="modal-b">
      <p>Con el último sospechoso desactivado el problema seguía, así que probablemente no lo causa un mod: puede ser el juego, la partida guardada o la caché.</p>
      <p class="muted">Ya volvimos a activar todo. Podés probar borrar la caché de miniaturas desde Herramientas o reparar el juego desde EA app o Steam.</p></div>
      <div class="modal-f"><button class="btn primary" data-close>Entendido</button></div>`);
    return;
  }
  openModal(`<div class="modal-h"><h2>Lo encontramos</h2></div><div class="modal-b">
    <p class="ff-big">El problema viene de:</p>
    <div class="ff-box"><b class="mono">${esc(found[0])}</b>${found.length > 1 ? `<br><span class="muted">y ${plural(found.length - 1, "archivo más que va con él", "archivos más que van con él")}</span>` : ""}</div>
    <p class="muted">Ya volvimos a activar todo lo demás. Conviene buscar una versión nueva en la página del creador. ¿Qué hacemos mientras tanto?</p></div>
    <div class="modal-f"><button class="btn" data-close>Dejarlo activo</button><button class="btn primary" id="ffKeepOff" data-write data-real>Dejarlo desactivado</button></div>`);
  $("#ffKeepOff").onclick = async () => { closeModal(); await setEnabled(found, false); };
}

export async function openBisect() {
  try {
    const st = await TAURI.core.invoke("bisect_status");
    if (st) { ffStep(st); return; }
  } catch (e) { toast(String(e)); return; }
  openModal(`<div class="modal-h"><h2>Buscar el mod que causa un problema</h2></div><div class="modal-b"><p class="muted">Contando tus mods…</p></div><div class="modal-f"><button class="btn" data-close>Cancelar</button></div>`);
  let files = 0, units = 0;
  try { [files, units] = await TAURI.core.invoke("bisect_preview"); } catch (e) { toast(String(e)); closeModal(); return; }
  const steps = Math.ceil(Math.log2(Math.max(units, 2))) + 1;
  openModal(`<div class="modal-h"><h2>Buscar el mod que causa un problema</h2></div><div class="modal-b">
    <p>Vamos a desactivar la mitad de tus mods, vos abrís el juego y nos contás si el problema sigue. Repetimos con la mitad sospechosa hasta encontrarlo.</p>
    <div class="ff-box"><b>Unas ${steps} pruebas</b> para ${plural(files, "archivo", "archivos")}. Nada se borra: al terminar todo vuelve como estaba.</div>
    <p class="muted">Los mods de juego se mueven con su carpeta entera, para no separar un script de sus archivos. Lo que ya tenías desactivado no se toca. Podés cerrar Modshelf entre prueba y prueba: la búsqueda sigue donde la dejaste.</p></div>
    <div class="modal-f"><button class="btn" data-close>Cancelar</button><button class="btn primary" id="ffGo" data-write data-real ${units < 2 ? "disabled" : ""}>Empezar</button></div>`);
  $("#ffGo").onclick = async () => {
    if (blocked()) return;
    $("#ffGo").disabled = true; $("#ffGo").textContent = "Desactivando la mitad…";
    try { const r = await TAURI.core.invoke("bisect_start"); lib(r.library); changed(); ffStep(r.status); }
    catch (e) { toast("No se pudo empezar: " + e); closeModal(); }
  };
}

/** Al abrir la app: si quedó una búsqueda a medias, retomarla. */
export async function resumeBisect() {
  try { const st = await TAURI?.core.invoke("bisect_status"); if (st) ffStep(st); } catch {}
}

/* ------------------------------ Sims al azar ------------------------------ */
/** Permite o impide que el juego use estas prendas al crear Sims al azar. */
export function openRandom(items) {
  const cas = items.filter(i => i.cat !== "Objetos" && i.kind !== "obj");
  if (!cas.length) { toast("Elegí prendas: los objetos no se usan en Sims al azar"); return; }
  const n = cas.length === 1 ? `«${esc(cas[0].short)}»` : plural(cas.length, "prenda", "prendas");
  openModal(`<div class="modal-h"><h2>Sims al azar</h2></div><div class="modal-b">
    <p>Cuando el juego crea Sims solo (vecinos, Sims de la calle, el botón de dados del CAS) puede ponerles ${n}. Elegí si querés que la siga usando.</p>
    <p class="muted">Vos podés seguir usándola en el CAS igual. Se cambia una marca dentro del archivo; el original queda en Modshelf_Backups y se puede deshacer desde el Historial.</p></div>
    <div class="modal-f"><button class="btn" data-close>Cancelar</button><div style="display:flex;gap:8px"><button class="btn" id="rndOn" data-write data-real>Permitir otra vez</button><button class="btn primary" id="rndOff" data-write data-real>No usar en Sims al azar</button></div></div>`);
  const go = async allow => {
    if (blocked()) return;
    $$(".modal button").forEach(b => b.disabled = true);
    const byFile = new Map();
    for (const it of cas) { const m = D.merges.get(it.merge); if (!m) continue; if (!byFile.has(m.p)) byFile.set(m.p, []); byFile.get(m.p).push(it.tgi); }
    const done = [], fails = [];
    let parts = 0;
    for (const [p, roots] of byFile) {
      try { const r = await TAURI.core.invoke("set_random", { p, roots, allow }); done.push(r); parts += r.changed; }
      catch (e) { fails.push(String(e)); }
    }
    closeModal();
    if (done.length) {
      changed();
      const rels = done.map(r => r.rel);
      pushUndo(`${allow ? "permitir" : "no usar"} en Sims al azar ${plural(cas.length, "prenda", "prendas")}`, async () => {
        try { await TAURI.core.invoke("undo_change", { restores: done.map(r => [r.rel, r.backup]), created: [] }); await hooks.refreshFiles?.(rels); }
        catch (e) { toast("No se pudo deshacer: " + e); }
      });
      await hooks.refreshFiles?.(rels);
      toast(`${allow ? "El juego vuelve a usar" : "El juego ya no usa"} ${n} en Sims al azar (${plural(parts, "color", "colores")})${fails.length ? `. Algunas no se pudieron: ${fails[0]}` : ""}`, { undo: true });
    } else toast("No se pudo: " + (fails[0] || "sin cambios"));
  };
  $("#rndOff").onclick = () => go(false);
  $("#rndOn").onclick = () => go(true);
}
