/* ============================== Páginas: Ordenar y acelerar, Historial y Ajustes ============================== */
import {
  $, $$, TAURI, D, S, store, APAR,
  fmt, esc, plural, fileCount, modsTotal, applyAppearance, saveAppearance,
  toast, undo, reveal, applyGuards, hooks, history, recorded, blocked, changed,
} from "./state.js";
import { pendingTop } from "./history.js";
import { openDisabled, openProfiles, openDuplicates, openBisect, openNoMesh } from "./mods.js";
import { appearanceHTML, wireSettingsAppearance, settingsThumbsHTML, wireSettingsThumbs, SET, clearCache, openModal, closeModal } from "./modals.js";

const START_VIEWS = [["home", "Inicio"], ["explorer", "Biblioteca"], ["conflicts", "Revisar"], ["tray", "Sims y lotes"], ["catalog", "Descargas"]];
const parentDir = p => String(p || "").replace(/[\\/][^\\/]+[\\/]?$/, "");
const simsDir = () => parentDir(store.L?.modsPath);

/* ------------------------------ Modo simple / avanzado ------------------------------ */
export function syncUISeg() {
  const cur = APAR.ui === "advanced" ? "advanced" : "simple";
  $$("[data-uimode]").forEach(b => { const on = b.dataset.uimode === cur; b.setAttribute("aria-checked", String(on)); b.classList.toggle("on", on); });
}
export function setUIMode(m) {
  const next = m === "advanced" ? "advanced" : "simple";
  if (APAR.ui === next) return;
  APAR.ui = next;
  applyAppearance(true); saveAppearance(); syncUISeg();
  // En Ajustes alcanza con el CSS: volver a dibujar la página haría perder el lugar.
  if (S.view !== "set") hooks.renderView?.(true);
  hooks.refreshChrome?.();
  toast(next === "advanced" ? "Modo avanzado: se ven archivos, claves y todas las herramientas." : "Modo simple: lo justo y en palabras simples.");
}

/* ------------------------------ Ordenar y acelerar ------------------------------ */
function looseCount() {
  let n = 0;
  D.merges.forEach(m => { if (!m.merged) n++; });
  D.files.forEach(f => { if (f.type === "package" && !f.error) n++; });
  return n;
}
function toolCard({ id, icon, title, desc, btn, primary, write, soon, adv }) {
  return `<section class="tool${adv ? " adv" : ""}"><span class="tool-ico ${icon}" aria-hidden="true"></span><div class="tool-txt"><h3>${esc(title)}${soon ? ' <span class="tag">Muy pronto</span>' : ""}</h3><p>${desc}</p></div>
    <button class="btn${primary ? " primary" : ""}" id="${id}" ${write ? "data-write data-real" : ""} ${soon ? "disabled" : ""}>${esc(btn)}</button></section>`;
}
export function renderToolsPage() {
  const loose = store.L ? looseCount() : 0;
  $("#view").innerHTML = `<div class="page"><div class="page-head"><h1><span class="simple">Ordenar y acelerar</span><span class="adv">Herramientas</span></h1>
    <p class="sub">Todo deja una copia de seguridad fuera de Mods y se puede deshacer desde el Historial.</p></div>
    <div class="tools-grid">
    ${toolCard({ id: "tMerge", icon: "merge", title: "Juntar archivos", primary: true, write: true, btn: "Juntar archivos…",
      desc: `${loose ? `Tenés <b>${loose.toLocaleString("es")}</b> archivos sueltos. ` : ""}Juntarlos en pocos archivos grandes hace que el juego cargue más rápido. Los mods de juego (scripts) no se juntan.` })}
    ${toolCard({ id: "tInstall", icon: "install", title: "Instalar mods", btn: "Instalar…",
      desc: "Desde un .zip, .rar, .7z o archivos sueltos. Antes de copiar nada ves qué trae y dónde va cada cosa." })}
    ${toolCard({ id: "tOrder", icon: "order", title: "Ordenar la carpeta Mods", write: true, btn: "Ver orden sugerido…",
      desc: "Pone los archivos sueltos de Mods en una carpeta por tipo (Ropa, Pelo, Construir y comprar, Mods de juego). Tus carpetas se respetan, y ves el antes y el después antes de mover nada." })}
    ${toolCard({ id: "tReview", icon: "review", title: "Prendas y archivos repetidos", btn: "Revisar",
      desc: `${D.conflicts.length ? `Hay <b>${D.conflicts.length.toLocaleString("es")}</b> grupos para revisar. ` : "No hay nada repetido. "}Quedarte con una sola copia libera espacio y evita sorpresas en el juego.` })}
    ${toolCard({ id: "tFF", icon: "ff", title: "Buscar el mod que causa un problema", write: true, btn: "Empezar a buscar…",
      desc: "¿El juego se traba, se cierra o algo se ve mal? Te guiamos desactivando la mitad de los mods por vez hasta encontrar al culpable." })}
    ${toolCard({ id: "tNoMesh", icon: "nomesh", title: "Prendas que no se ven", btn: "Buscar…",
      desc: "Encuentra recolores a los que les falta la prenda original (o un pack que no tenés) y por eso salen invisibles en el juego." })}
    ${toolCard({ id: "tOff", icon: "off", title: "Mods desactivados", btn: "Ver desactivados…",
      desc: "Lo que desactivaste no se borra: el juego no lo carga hasta que lo vuelvas a activar desde acá." })}
    ${toolCard({ id: "tProf", icon: "prof", title: "Perfiles", btn: "Perfiles…",
      desc: "Guardá qué mods tenés activos y cambiá entre combinaciones, por ejemplo una partida sin mods de juego." })}
    ${toolCard({ id: "tDup", icon: "dup", title: "Archivos duplicados exactos", write: true, btn: "Buscar copias…",
      desc: "Encuentra archivos idénticos byte a byte (el mismo mod bajado dos veces) y saca las copias de más, con deshacer." })}
    ${toolCard({ id: "tCache", icon: "cache", title: "Borrar la caché de miniaturas del juego", write: true, adv: true, btn: "Borrar caché",
      desc: `Borra <span class="mono">localthumbcache.package</span> (${fmt(S.cacheSize || 0)}) para que el juego rehaga las miniaturas después de cambiar mods.` })}
    ${toolCard({ id: "tRescan", icon: "rescan", title: "Volver a leer la carpeta Mods", adv: true, btn: "Volver a leer",
      desc: "Lee de nuevo solo los archivos que cambiaron desde la última vez." })}
    </div></div>`;
  $("#tMerge").onclick = () => hooks.openWizard?.();
  $("#tInstall").onclick = () => hooks.go?.("install");
  $("#tOrder").onclick = () => openOrganize();
  $("#tOff").onclick = openDisabled;
  $("#tProf").onclick = openProfiles;
  $("#tFF").onclick = openBisect;
  $("#tDup").onclick = openDuplicates;
  $("#tNoMesh").onclick = openNoMesh;
  $("#tReview").onclick = () => hooks.go?.("conflicts");
  $("#tCache").onclick = clearCache;
  $("#tRescan").onclick = () => hooks.boot?.(true);
  applyGuards($("#view"));
}

/* ------------------------------ Historial ------------------------------ */
export function renderHistory() {
  const when = secs => {
    const t = new Date(secs * 1000), hm = t.toLocaleTimeString("es", { hour: "2-digit", minute: "2-digit" });
    return t.toDateString() === new Date().toDateString() ? hm : `${t.toLocaleDateString("es", { day: "2-digit", month: "2-digit" })} ${hm}`;
  };
  const top = pendingTop(history.entries), back = simsDir() ? simsDir() + "\\Modshelf_Backups" : "Modshelf_Backups";
  const rows = history.entries.map(e => {
    const isTop = e === top, stuck = isTop && (!e.available || history.failedId === e.id);
    const actions = isTop ? `<span class="f-act">${stuck ? '<button class="btn sm ghost" id="hDrop">Quitar de la lista</button>' : ""}${e.available ? `<button class="btn sm" data-write data-real id="hUndo" data-off="${history.busy ? 1 : 0}">${history.busy ? "Deshaciendo…" : "Deshacer"}</button>` : ""}</span>` : "<span></span>";
    return `<div class="hrow"><span class="mono muted">${when(e.time)}</span><span class="hl">${e.undone ? '<span class="tag">Deshecho</span> ' : ""}${esc(e.label)}${!e.available ? ' <span class="tag amber">Sus copias ya no están</span>' : ""}</span>${actions}</div>`;
  }).join("");
  $("#view").innerHTML = `<div class="page"><div class="page-head"><h1>Historial</h1>
    <p class="sub">Los cambios en esta carpeta Mods, del más nuevo al más viejo. Se guardan al cerrar Modshelf y se deshacen en orden, empezando por el último.</p></div>
    <section class="panel">${rows || '<div class="empty" style="padding:36px"><h3>Todavía no hiciste cambios</h3><p>Cuando juntes, muevas o quites algo, aparece acá con su botón para deshacer.</p></div>'}</section>
    <section class="panel note-panel"><div class="np-ico" aria-hidden="true"></div><div><b>Las copias quedan hasta que las borres.</b> Cada cambio que reescribe o saca un archivo guarda el original en
    <span class="mono path">${esc(back)}</span>, fuera de Mods para que el juego no los cargue. Desde Ajustes ves cuánto ocupan.</div></section></div>`;
  const u = $("#hUndo"); if (u) u.onclick = () => undo();
  const d = $("#hDrop"); if (d) d.onclick = () => confirmDrop(top);
  applyGuards($("#view"));
}

function confirmDrop(entry) {
  openModal(`<div class="modal-h"><h2>¿Quitar este cambio de la lista?</h2></div><div class="modal-b">
    <p>${esc(entry.label)}</p><p class="muted">No se toca ningún archivo: solo deja de ofrecerse deshacerlo, y vas a poder deshacer los cambios anteriores.</p></div>
    <div class="modal-f"><button class="btn" data-close>Cancelar</button><button class="btn primary" id="dropOk">Quitar de la lista</button></div>`);
  $("#dropOk").onclick = async () => { closeModal(); await history.discard(entry.id); };
}

/** Antes de deshacer algo de otra sesión o cuyos archivos cambiaron por fuera. */
export function confirmUndo(entry, check) {
  const date = new Date(entry.time * 1000).toLocaleDateString("es", { day: "2-digit", month: "2-digit", year: "numeric" });
  openModal(`<div class="modal-h"><h2>¿Deshacer este cambio?</h2></div><div class="modal-b">
    <p>${esc(entry.label)}</p>
    ${check.previousSession ? `<p>Es de una sesión anterior, del ${date}.</p>` : ""}
    ${check.changed ? `<p>${plural(check.changed, "archivo cambió", "archivos cambiaron")} desde ese cambio. Al deshacer vuelve la versión de antes.</p>` : ""}
    <p class="muted">Los archivos que se reemplacen quedan guardados en Modshelf_Backups, en una carpeta con la fecha de hoy.</p></div>
    <div class="modal-f"><button class="btn" data-close>Cancelar</button><button class="btn primary" data-write data-real id="undoOk">Deshacer</button></div>`);
  $("#undoOk").onclick = () => { closeModal(); history.undo(entry.id); };
}

/* ------------------------------ Copias de seguridad ------------------------------ */
async function showBackups() {
  const el = $("#bkInfo");
  if (!el || !TAURI) return;
  let u;
  try { u = await TAURI.core.invoke("backups_info"); } catch (e) { el.textContent = String(e); return; }
  el.textContent = u.sets ? `Las copias ocupan ${fmt(u.bytes)} (${plural(u.sets, "cambio", "cambios")}).` : "Todavía no hay copias guardadas.";
  $$("[data-clean]").forEach(b => { b.dataset.off = u.sets ? "0" : "1"; b.onclick = () => confirmClean(+b.dataset.clean, u); });
  applyGuards($("#s-seg"));
}

function confirmClean(days, total) {
  if (blocked()) return;
  openModal(`<div class="modal-h"><h2>${days ? `¿Borrar las copias de más de ${days} días?` : "¿Borrar todas las copias?"}</h2></div><div class="modal-b">
    <p>${days ? `Se borran para siempre las copias anteriores a ${days} días.` : `Se borran para siempre todas las copias (${fmt(total.bytes)}).`}</p>
    <p>Los cambios que dependían de ellas ya no se van a poder deshacer.</p>
    <p class="muted">Ojo: si sacaste o reemplazaste un archivo, la copia puede ser el único original que te queda. Tus archivos de Mods no se tocan.</p></div>
    <div class="modal-f"><button class="btn" data-close>Cancelar</button><button class="btn danger" data-write data-real id="cleanOk">Borrar copias</button></div>`);
  $("#cleanOk").onclick = async () => {
    const b = $("#cleanOk"); b.disabled = true; b.textContent = "Borrando…";
    try {
      const r = await TAURI.core.invoke("backups_clean", { olderThanDays: days });
      toast(r.sets ? `Se liberaron ${fmt(r.bytes)}` : "No había copias tan viejas para borrar");
    } catch (e) { toast("No se pudieron borrar las copias: " + e); }
    closeModal();
    await history.refresh();
    showBackups();
  };
}

async function copyDiagnostics() {
  try {
    const text = await TAURI.core.invoke("diagnostics", { lang: APAR.lang || "es" });
    await navigator.clipboard.writeText(text);
    toast("Diagnóstico copiado: pegalo en tu reporte");
  } catch (e) { toast("No se pudo copiar el diagnóstico: " + e); }
}

/* ------------------------------ Ajustes ------------------------------ */
const SECS = [["s-ap", "Apariencia"], ["s-modo", "Modo de uso"], ["s-carp", "Carpetas"], ["s-seg", "Seguridad y copias"], ["s-dl", "Descargas"], ["s-rend", "Rendimiento", true], ["s-about", "Acerca de"]];

function wireCopy(root) {
  $$("[data-copy]", root).forEach(b => b.onclick = () => navigator.clipboard?.writeText(b.dataset.copy).then(() => toast("Ruta copiada"), () => toast("No se pudo copiar")));
}
function pathBox(path, btns = "") {
  return `<div class="pathbox"><span class="mono" title="${esc(path)}">${esc(path)}</span><button class="btn sm ghost" data-copy="${esc(path)}" title="Copiar la ruta">Copiar</button>${btns}</div>`;
}
function modeCard(mode, title, desc) {
  const on = (APAR.ui === "advanced" ? "advanced" : "simple") === mode;
  return `<button type="button" class="mcard${on ? " on" : ""}" role="radio" aria-checked="${on}" data-uimode="${mode}"><b>${esc(title)}</b><span>${esc(desc)}</span></button>`;
}
function settingsHTML(sys) {
  const L = store.L, mods = L?.modsPath || "—", sims = simsDir();
  const disk = L?.hdd === true ? "disco mecánico" : L?.hdd === false ? "disco sólido" : "";
  const cf = sys?.curseforge;
  return `<div class="set-layout"><nav class="set-nav" aria-label="Secciones de Ajustes">${SECS.map(([id, n, adv]) => `<a href="#${id}" data-sec="${id}" class="${adv ? "adv" : ""}">${esc(n)}</a>`).join("")}</nav>
  <div class="set-scroll" id="setPage"><div class="set-inner">
   <h1>Ajustes</h1><p class="sub">Los cambios se aplican al momento y quedan guardados en esta computadora.</p>
   <div id="s-ap">${appearanceHTML()}</div>

   <section class="panel set-sec" id="s-modo" aria-label="Modo de uso"><div class="panel-h">Modo de uso</div><div class="set-body">
     <div class="mcards" role="radiogroup" aria-label="Modo de uso">
      ${modeCard("simple", "Simple", "Lo importante, en palabras simples. Ideal para empezar o si no te interesa lo técnico.")}
      ${modeCard("advanced", "Avanzado", "Nombres de archivo, claves, recursos y todas las herramientas. Para creadores y modders.")}</div>
     <div class="set-row"><label class="set-lbl" for="stLang">Idioma</label><div><select class="select" id="stLang" data-no-tr><option value="es" ${APAR.lang !== "en" ? "selected" : ""}>Español</option><option value="en" ${APAR.lang === "en" ? "selected" : ""}>English</option></select></div></div>
     <div class="set-row"><label class="set-lbl" for="stStart">Pantalla al abrir</label><div><select class="select" id="stStart">${START_VIEWS.map(([v, n]) => `<option value="${v}" ${APAR.startView === v ? "selected" : ""}>${n}</option>`).join("")}</select></div></div>
     <div class="set-row"><label class="set-lbl" for="stLib">La Biblioteca empieza</label><div><select class="select" id="stLib"><option value="type" ${APAR.libBy !== "folder" ? "selected" : ""}>Por tipo (como en el juego)</option><option value="folder" ${APAR.libBy === "folder" ? "selected" : ""}>Por carpeta</option></select></div></div>
     <div class="set-row"><span class="set-lbl">Descargas nuevas</span><div><label class="org-opt"><input type="checkbox" id="stNotifyDl" ${APAR.notifyDl !== false ? "checked" : ""}> Avisarme cuando baje un mod nuevo a mi carpeta Descargas</label></div></div>
     <div class="set-row"><span class="set-lbl">Miniaturas</span><div><label class="org-opt"><input type="checkbox" id="stPreThumbs" ${APAR.preThumbs !== false ? "checked" : ""}> Preparar en segundo plano las miniaturas de lo que no trae foto</label><p class="set-hint">Se dibujan desde el modelo 3D cuando la app está quieta, así al navegar ya están listas.</p></div></div>
   </div></section>

   <section class="panel set-sec" id="s-carp" aria-label="Carpetas"><div class="panel-h">Carpetas</div><div class="set-body">
     <div class="folder"><div class="f-h"><b>Carpeta Mods</b>${sys?.modsEnv ? '<span class="tag blue">Carpeta de prueba</span>' : sys?.modsCustom ? '<span class="tag">Elegida a mano</span>' : '<span class="tag green">Encontrada sola</span>'}</div>
      ${pathBox(mods, '<button class="btn sm" id="stOpenMods">Abrir en el Explorador</button>')}
      ${sys && !sys.modsEnv ? `<div class="f-act"><button class="btn sm" id="stPickMods">Elegir otra carpeta…</button>${sys.modsCustom ? '<button class="btn sm ghost" id="stAutoMods">Volver a buscarla sola</button>' : ""}</div>` : ""}
      <div class="set-hint">${L ? `${fileCount().toLocaleString("es")} archivos · ${fmt(modsTotal())}${disk ? ` · ${disk}` : ""}` : ""}</div></div>
     ${sims ? `<div class="folder"><div class="f-h"><b>Sims y lotes guardados (Tray)</b></div>${pathBox(sims + "\\Tray")}</div>` : ""}
     <div class="set-hint">Modshelf busca tu carpeta Mods en Documentos\\Electronic Arts. Si tu juego la tiene en otro lado, tocá «Elegir otra carpeta…» y elegí la carpeta que se llama Mods. <span class="adv">Para probar con una copia sin tocar la elegida, abrí Modshelf con la variable <span class="mono">MODSHELF_MODS</span>.</span></div>
   </div></section>

   <section class="panel set-sec" id="s-seg" aria-label="Seguridad y copias"><div class="panel-h">Seguridad y copias</div><div class="set-body">
     <div class="folder"><div class="f-h"><b>Copias de seguridad</b></div>${pathBox(sims ? sims + "\\Modshelf_Backups" : "Modshelf_Backups")}
      <div class="set-hint">Antes de cambiar un archivo, Modshelf guarda el original acá, fuera de Mods para que el juego no lo cargue. Desde el Historial deshacés los cambios, también después de cerrar la app.</div>
      <div class="set-hint" id="bkInfo" aria-live="polite">Calculando cuánto ocupan…</div>
      <div class="f-act"><button class="btn sm" data-clean="30" data-write data-real data-off="1">Borrar las de más de 30 días…</button><button class="btn sm ghost" data-clean="0" data-write data-real data-off="1">Borrar todas…</button></div></div>
     <div class="set-row"><div class="set-lbl">Con el juego abierto</div><div class="set-hint" style="margin:0">Los cambios quedan en pausa hasta que cierres Los Sims 4: tocar archivos con el juego abierto puede romper la partida.</div></div>
   </div></section>

   <section class="panel set-sec" id="s-dl" aria-label="Descargas"><div class="panel-h">Descargas</div><div class="set-body">
     <div class="set-row"><div class="set-lbl">Catálogo de CurseForge</div><div>${cf ? '<span class="tag green">Conectado</span>' : '<span class="tag amber">Esperando aprobación</span> <span class="set-hint" style="display:inline">Pedimos acceso a CurseForge; cuando lo aprueben vas a poder buscar e instalar desde Modshelf.</span>'}</div></div>
     <div class="set-row"><div class="set-lbl">Carpeta que se mira</div><div class="set-hint" style="margin:0">Tu carpeta Descargas de Windows, con lo que bajaste en los últimos 14 días.</div></div>
   </div></section>

   <div id="s-rend" class="adv"><div id="setThumbsWrap">${settingsThumbsHTML(sys)}</div></div>

   <section class="panel set-sec" id="s-about" aria-label="Acerca de"><div class="panel-h">Acerca de</div><div class="set-body">
     <div class="set-row"><div class="set-lbl">Modshelf</div><div><span id="stVer">—</span> · Licencia MIT</div></div>
     <div class="set-row"><div class="set-lbl">Actualizaciones</div><div class="f-act"><button class="btn sm" id="stUpd">Buscar actualizaciones</button><span class="muted" id="stUpdMsg" aria-live="polite"></span></div></div>
     <div class="set-row"><span class="set-lbl">Al abrir</span><div><label class="org-opt"><input type="checkbox" id="stUpdAuto" ${APAR.updateCheck !== false ? "checked" : ""}> Avisarme si hay una versión nueva de Modshelf</label><p class="set-hint">Consulta la última Release en GitHub. No manda datos tuyos.</p></div></div>
     <div class="set-row"><div class="set-lbl">¿Algo falló?</div><div><button class="btn sm" id="stDiag">Copiar diagnóstico</button><p class="set-hint">Versión, datos generales y últimos errores, sin rutas de tu PC ni tu nombre. Puede nombrar archivos de Mods: revisalo antes de pegarlo en un reporte en github.com/TizianoBertinetti/modshelf/issues.</p></div></div>
     <div class="set-row"><div class="set-lbl">Atajos de teclado</div><div><button class="btn sm" id="stKeys">Ver atajos</button></div></div>
   </div></section>
  </div></div></div>`;
}
export async function renderSettingsPage() {
  let sys = SET.sys;
  $("#view").innerHTML = settingsHTML(sys);
  wireSettings();
  if (!TAURI) return;
  try { sys = SET.sys = await TAURI.core.invoke("get_settings"); } catch (e) { toast("No se pudieron leer los ajustes: " + e); return; }
  if (S.view !== "set") return;
  const keep = $("#setPage")?.scrollTop || 0;
  $("#view").innerHTML = settingsHTML(sys);
  wireSettings();
  $("#setPage").scrollTop = keep;
  if (sys && !SET.est) TAURI.core.invoke("thumb_estimate").then(x => {
    SET.est = x;
    const w = $("#setThumbsWrap");
    if (w && SET.sys) { w.innerHTML = settingsThumbsHTML(SET.sys); wireSettingsThumbs(); }
  }).catch(() => {});
}
function wireSettings() {
  const root = $("#setPage");
  wireSettingsAppearance(root);
  wireSettingsThumbs();
  $$("[data-uimode]", root).forEach(b => b.onclick = () => setUIMode(b.dataset.uimode));
  $("#stNotifyDl").onchange = e => { APAR.notifyDl = e.target.checked; saveAppearance(); };
  $("#stPreThumbs").onchange = e => { APAR.preThumbs = e.target.checked; saveAppearance(); };
  // Cambiar de idioma recarga la interfaz (los textos se traducen al dibujarse).
  $("#stLang").onchange = e => { APAR.lang = e.target.value; saveAppearance(); location.reload(); };
  $("#stStart").onchange = e => { APAR.startView = e.target.value; saveAppearance(); toast("Listo: Modshelf va a abrir en " + START_VIEWS.find(x => x[0] === e.target.value)[1]); };
  $("#stLib").onchange = e => { APAR.libBy = e.target.value; saveAppearance(); };
  $("#stOpenMods").onclick = () => reveal(".");
  const pick = $("#stPickMods"); if (pick) pick.onclick = pickModsDir;
  const auto = $("#stAutoMods"); if (auto) auto.onclick = () => setModsDir(null);
  $("#stKeys").onclick = () => hooks.openHelp?.();
  $("#stUpd").onclick = checkUpdate;
  $("#stUpdAuto").onchange = e => { APAR.updateCheck = e.target.checked; saveAppearance(); };
  $("#stDiag").onclick = copyDiagnostics;
  showBackups();
  wireCopy(root);
  if (TAURI?.app?.getVersion) TAURI.app.getVersion().then(v => { const el = $("#stVer"); if (el) el.textContent = "Versión " + v; }).catch(() => {});
  // Índice lateral: lleva a cada sección y marca en cuál estás.
  const nav = $$(".set-nav a");
  nav.forEach(a => a.onclick = e => { e.preventDefault(); $("#" + a.dataset.sec)?.scrollIntoView({ behavior: APAR.reduceMotion ? "auto" : "smooth", block: "start" }); });
  const spy = () => {
    const top = root.getBoundingClientRect().top + 40;
    let cur = SECS[0][0];
    SECS.forEach(([id]) => { const el = $("#" + id); if (el && el.offsetParent && el.getBoundingClientRect().top <= top) cur = id; });
    nav.forEach(a => a.classList.toggle("on", a.dataset.sec === cur));
  };
  root.onscroll = () => requestAnimationFrame(spy);
  spy();
}

/* ------------------------------ Carpeta Mods elegida a mano ------------------------------ */
async function pickModsDir() {
  if (!TAURI?.dialog) return;
  let dir;
  try { dir = await TAURI.dialog.open({ directory: true, multiple: false, title: "Elegí la carpeta Mods de Los Sims 4" }); } catch (e) { toast("No se pudo abrir el selector: " + e); return; }
  if (!dir) return;
  setModsDir(Array.isArray(dir) ? dir[0] : dir);
}
async function setModsDir(path) {
  try {
    const now = await TAURI.core.invoke("set_mods_dir", { path });
    SET.sys = null; SET.est = null; store.TR = null;
    toast("Carpeta Mods: " + now);
    await hooks.boot?.(true, true);
    if (S.view === "set") renderSettingsPage();
  } catch (e) { toast(String(e)); }
}

/* ------------------------------ Ordenar la carpeta Mods ------------------------------ */
const ORG = { byCreator: false, folders: false, plan: null, busy: false, error: "" };
const top = rel => rel.includes("\\") ? rel.split("\\")[0] : "";
function orgHTML() {
  const p = ORG.plan;
  const head = `<div class="modal-h"><h2>Ordenar la carpeta Mods</h2></div>`;
  if (ORG.error) return `${head}<div class="modal-b"><p>${esc(ORG.error)}</p></div><div class="modal-f"><button class="btn" data-close>Cerrar</button></div>`;
  if (!p) return `${head}<div class="modal-b"><p class="muted">Mirando qué hay en cada archivo…</p></div><div class="modal-f"><button class="btn" data-close>Cancelar</button></div>`;
  const kept = [];
  if (p.already) kept.push(`${plural(p.already, "archivo ya está", "archivos ya están")} en su carpeta`);
  if (p.keptScripts) kept.push(`${plural(p.keptScripts, "archivo queda", "archivos quedan")} junto a su mod de juego (script), para que siga funcionando`);
  if (p.keptPending) kept.push(`${plural(p.keptPending, "archivo todavía se está", "archivos todavía se están")} leyendo: volvé a abrir esta ventana en un rato`);
  if (p.keptFolders) kept.push(`${plural(p.keptFolders, "archivo ya está", "archivos ya están")} en tus carpetas y no se tocan`);
  if (p.keptError) kept.push(`${plural(p.keptError, "archivo dañado queda", "archivos dañados quedan")} donde está`);
  if (!p.moves.length) return `${head}<div class="modal-b"><p><b>No hay archivos sueltos para ordenar.</b></p>${kept.length ? `<p class="org-note">${kept.map(esc).join(". ")}.</p>` : ""}
    <label class="org-opt"><input type="checkbox" id="orgDirs" ${ORG.folders ? "checked" : ""}>Reordenar también lo que ya está en carpetas <span class="muted">(deshace tu orden actual)</span></label></div><div class="modal-f"><button class="btn" data-close>Cerrar</button></div>`;
  const today = {};
  p.moves.forEach(m => { const t = top(m.from) || "(sueltos en Mods)"; today[t] = (today[t] || 0) + 1; });
  const todayList = Object.entries(today).sort((a, b) => b[1] - a[1]);
  const li = ([n, c]) => `<li><span class="fold">${esc(n)}</span><span class="n">${c.toLocaleString("es")}</span></li>`;
  return `${head}<div class="modal-b">
    <p class="muted">${p.moves.length === 1 ? "Se mueve <b>1</b> archivo" : `Se mueven <b>${p.moves.length.toLocaleString("es")}</b> archivos`} a una carpeta según su contenido. Los archivos no cambian: solo de lugar.</p>
    <div class="org-cols" style="margin-top:12px">
      <div class="org-col"><h3>Hoy</h3><ul class="org-list">${todayList.slice(0, 8).map(li).join("")}${todayList.length > 8 ? `<li class="muted">y ${todayList.length - 8} carpetas más</li>` : ""}</ul></div>
      <div class="org-arrow" aria-hidden="true">→</div>
      <div class="org-col"><h3>Sugerido</h3><ul class="org-list">${Object.entries(p.byFolder).sort((a, b) => b[1] - a[1]).map(li).join("")}</ul></div>
    </div>
    <label class="org-opt"><input type="checkbox" id="orgCre" ${ORG.byCreator ? "checked" : ""}>Separar también por creador (por ejemplo, Pelo\\Creador)</label>
    <label class="org-opt"><input type="checkbox" id="orgDirs" ${ORG.folders ? "checked" : ""}>Reordenar también lo que ya está en carpetas <span class="muted">(deshace tu orden actual)</span></label>
    <div class="org-sample adv">${p.moves.slice(0, 200).map(m => `<div class="mono" title="${esc(m.from)} → ${esc(m.to)}">${esc(m.from)} → ${esc(m.to)}</div>`).join("")}${p.moves.length > 200 ? `<div class="muted">y ${p.moves.length - 200} más…</div>` : ""}</div>
    <p class="org-note">${kept.length ? esc(kept.join(". ")) + ". " : ""}Las carpetas que queden vacías se borran. Podés deshacerlo desde el Historial.</p>
  </div><div class="modal-f"><button class="btn" data-close>Cancelar</button><button class="btn primary" id="orgGo" data-write data-real data-off="${ORG.busy ? 1 : 0}">${ORG.busy ? "Ordenando…" : `Ordenar ${plural(p.moves.length, "archivo", "archivos")}`}</button></div>`;
}
function orgShow() {
  openModal(orgHTML(), { wide: true, kind: "org", keep: true });
  const c = $("#orgCre"); if (c) c.onchange = () => { ORG.byCreator = c.checked; orgPlan(); };
  const d = $("#orgDirs"); if (d) d.onchange = () => { ORG.folders = d.checked; orgPlan(); };
  const g = $("#orgGo"); if (g) g.onclick = orgApply;
}
async function orgPlan() {
  ORG.plan = null; ORG.error = ""; orgShow();
  try { ORG.plan = await TAURI.core.invoke("plan_organize", { byCreator: ORG.byCreator, includeFolders: ORG.folders }); }
  catch (e) { ORG.error = "No se pudo armar el orden: " + e; }
  if ($("#modal")?.dataset.kind === "org") orgShow();
}
export function openOrganize() {
  if (!TAURI || !store.L) return;
  orgPlan();
}
async function orgApply() {
  if (blocked() || ORG.busy) return;
  ORG.busy = true; orgShow();
  try {
    const r = await TAURI.core.invoke("apply_organize");
    ORG.busy = false; closeModal(); changed();
    const canUndo = await recorded();
    hooks.showLibrary?.(r.library);
    toast(`Listo: ${plural(r.moves.length, "archivo ordenado", "archivos ordenados")} en carpetas`, { undo: canUndo });
  } catch (e) {
    ORG.busy = false;
    toast("No se pudo ordenar: " + e);
    if ($("#modal")?.dataset.kind === "org") orgPlan();
  }
}

/* ------------------------------ Bienvenida (primera vez) ------------------------------ */
const WEL_KEY = "modshelf-bienvenida";
let welStep = 0;
export function maybeWelcome() {
  try { if (localStorage.getItem(WEL_KEY)) return; } catch { return; }
  if (!store.L || $("#backdrop").classList.contains("show")) return;
  welStep = 0; welShow();
}
function welDone() { try { localStorage.setItem(WEL_KEY, "1"); } catch {} }
function welShow() {
  const L = store.L, bars = [0, 1, 2].map(i => `<i class="${i <= welStep ? "on" : ""}"></i>`).join("");
  const body = [
    `<h2>Encontramos tu carpeta Mods</h2><p>Modshelf va a mirar y ordenar lo que hay acá. Si tu juego usa otra carpeta, la podés cambiar en Ajustes cuando quieras.</p>${pathBox(L.modsPath || "")}`,
    `<h2>Nunca borramos nada</h2><p>Antes de cambiar un archivo guardamos el original en una carpeta de copias, fuera de Mods para que el juego no la cargue. Cualquier cambio se deshace con un clic desde el Historial.</p><p>Y mientras Los Sims 4 esté abierto, no tocamos nada.</p>`,
    `<h2>Ya revisamos tu carpeta</h2><div class="wel-stats"><div><b>${fileCount().toLocaleString("es")}</b><span>archivos</span></div><div><b>${D.merges.size.toLocaleString("es")}</b><span>con prendas u objetos</span></div><div><b>${D.conflicts.length.toLocaleString("es")}</b><span>para revisar</span></div></div>${L.pending ? "<p>Todavía estamos leyendo algunas prendas: los números se completan solos en un rato.</p>" : ""}<p>En Inicio vas a ver qué conviene hacer primero. ¿Preferís ver todos los detalles técnicos? Elegí el modo avanzado en Ajustes.</p>`,
  ][welStep];
  openModal(`<div class="modal-b wel"><div class="wel-steps" aria-label="Paso ${welStep + 1} de 3">${bars}</div>${body}</div>
    <div class="modal-f"><button class="btn ghost" id="welSkip">${welStep < 2 ? "Saltear" : ""}</button><div style="display:flex;gap:8px">${welStep ? '<button class="btn" id="welBack">Atrás</button>' : ""}<button class="btn primary" id="welNext">${welStep < 2 ? "Siguiente" : "Empezar"}</button></div></div>`, { kind: "wel" });
  wireCopy($("#modal"));
  const skip = $("#welSkip"); if (welStep >= 2) skip.style.visibility = "hidden";
  skip.onclick = () => { welDone(); closeModal(); };
  const back = $("#welBack"); if (back) back.onclick = () => { welStep--; welShow(); };
  $("#welNext").onclick = () => { if (welStep < 2) { welStep++; welShow(); } else { welDone(); closeModal(); } };
}

/* ------------------------------ Actualizaciones de Modshelf ------------------------------ */
export function showUpdate(u) {
  openModal(`<div class="modal-h"><h2>Hay una versión nueva de Modshelf</h2></div><div class="modal-b">
    <p>Tenés la <b>${esc(u.current)}</b> y está disponible la <b>${esc(u.version)}</b>.</p>
    ${u.notes ? `<div class="ff-box">${esc(u.notes).replace(/\n/g, "<br>")}</div>` : ""}
    <p class="muted">Se baja, se instala y Modshelf se vuelve a abrir solo. Tus mods, ajustes y copias de seguridad no se tocan.</p></div>
    <div class="modal-f"><button class="btn" data-close>Más tarde</button><button class="btn primary" id="updGo">Actualizar ahora</button></div>`);
  $("#updGo").onclick = async () => {
    $("#updGo").disabled = true; $("#updGo").textContent = "Bajando…";
    try { await TAURI.core.invoke("install_update"); }
    catch (e) { toast(String(e)); $("#updGo").disabled = false; $("#updGo").textContent = "Reintentar"; }
  };
}

async function checkUpdate() {
  const b = $("#stUpd"), msg = $("#stUpdMsg");
  if (!TAURI) return;
  b.disabled = true; msg.textContent = "Buscando…";
  try {
    const u = await TAURI.core.invoke("check_update");
    if (!u.version) msg.textContent = `Ya tenés la última versión (${u.current}).`;
    else { msg.textContent = ""; showUpdate(u); }
  } catch (e) { msg.textContent = String(e); }
  b.disabled = false;
}
