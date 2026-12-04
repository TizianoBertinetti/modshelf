/* ============================== Modales, Ajustes, Ayuda y Paleta ============================== */
import {
  $, $$, TAURI, D, S, store, TU, APAR, APAR_DEFAULT, THUMB_SIZES, ACCENTS,
  fmt, esc, mergeSize, applyAppearance, saveAppearance, resolveTheme,
  applyGuards, blocked, toast, undo, hooks,
} from "./state.js";

let lastFocus = null;

export function openModal(html, o = {}) {
  const open = $("#backdrop").classList.contains("show"), m = $("#modal");
  if (!open) lastFocus = document.activeElement;
  const prevId = open && m.contains(document.activeElement) ? document.activeElement.id : "";
  m.className = "modal" + (o.wide ? " wide" : "");
  m.dataset.kind = o.kind || "";
  m.innerHTML = html;
  $("#backdrop").classList.add("show");
  $$("[data-close]", m).forEach(b => b.onclick = closeModal);
  applyGuards(m);
  const again = o.keep && prevId && m.querySelector("#" + CSS.escape(prevId));
  if (again && !again.disabled) again.focus();
  else {
    const f = m.querySelector("input:not([disabled]):not([type=checkbox]):not([type=radio]),.btn.primary:not(:disabled),.btn.danger:not(:disabled),button:not(:disabled)");
    if (f) f.focus();
    else { m.tabIndex = -1; m.focus(); }
  }
}
export function closeModal() {
  if (store.WZ && store.WZ.busy) return;
  if (store.RS_BUSY) return;
  if (TU.busy) return;
  $("#backdrop").classList.remove("show");
  if (lastFocus && document.contains(lastFocus)) lastFocus.focus();
  lastFocus = null;
}
export function wireModalBackdrop() {
  $("#backdrop").addEventListener("mousedown", e => { if (e.target.id === "backdrop") closeModal(); });
}
export function trapFocus(e, root) {
  if (e.key !== "Tab") return;
  const f = $$("button:not(:disabled),input:not(:disabled),select:not(:disabled),[tabindex='0']", root).filter(x => x.offsetParent !== null);
  if (!f.length) { e.preventDefault(); return; }
  const a = f[0], z = f.at(-1);
  if (e.shiftKey && document.activeElement === a) { e.preventDefault(); z.focus(); }
  else if (!e.shiftKey && document.activeElement === z) { e.preventDefault(); a.focus(); }
}

export function openHelp() {
  const keys = [
    ["Ctrl+K", "Paleta de comandos"], ["Ctrl+M", "Combinar archivos"],
    ["Ctrl+I", "Instalar mods"], ["Ctrl+Z", "Deshacer"],
    ["Ctrl+F", "Buscar en el archivo"], ["Ctrl+A", "Seleccionar lo visible"],
    ["Supr", "Quitar la selección"], ["← → ↑ ↓", "Moverse entre ítems"],
    ["Espacio", "Sumar o quitar el ítem activo"], ["Enter", "Ver el ítem activo en 3D"],
    ["Esc", "Deseleccionar o cerrar"], ["Alt+1 … Alt+5", "Ir a cada sección"],
    ["?", "Esta ayuda"],
  ];
  openModal(`<div class="modal-h"><h2>Atajos de teclado</h2></div><div class="modal-b"><table><tbody>${keys.map(([k, d]) => `<tr><td><span class="kbd">${k}</span></td><td>${d}</td></tr>`).join("")}</tbody></table></div><div class="modal-f"><span></span><button class="btn" data-close>Cerrar</button></div>`);
}

export async function clearCache() {
  if (blocked()) return;
  try {
    const n = await TAURI.core.invoke("clear_thumb_cache");
    S.cacheDirty = false; S.cacheSize = 0;
    hooks.refreshChrome?.();
    if (S.view === "home") hooks.renderView?.();
    toast(n ? `Se borró localthumbcache.package (${fmt(n)}). El juego la vuelve a crear al abrir.` : "No había caché de miniaturas para borrar.");
  } catch (e) { toast(String(e)); }
}

/* ------------------------------ Ajustes ------------------------------ */
const SET = { est: null, prog: null, sys: null };

function appearanceHTML() {
  const isDark = resolveTheme(APAR.theme) === "dark";
  const sysRM = window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  const seg = (id, label, opts, cur) => `<div class="seg-group" role="radiogroup" aria-label="${esc(label)}" data-seg-id="${id}">${opts.map(([v, t]) => `<button type="button" role="radio" aria-checked="${cur === v}" data-ap="${id}" data-val="${v}">${esc(t)}</button>`).join("")}</div>`;
  return `<section class="panel set-sec" aria-label="Apariencia">
    <div class="panel-h">Apariencia<button type="button" class="btn sm ghost" id="apReset">Restablecer apariencia</button></div>
    <div class="set-body">
      <div class="set-row"><div class="set-lbl">Tema</div><div>${seg("theme", "Tema", [["light", "Claro (papel)"], ["dark", "Oscuro (laca)"], ["system", "Según Windows"]], APAR.theme)}</div></div>
      <div class="set-row top"><div class="set-lbl">Color de acento<div class="set-hint">Contraste AA en claro y oscuro</div></div>
        <div class="swatches-ac" role="radiogroup" aria-label="Color de acento" id="apAccents">${ACCENTS.map(a => {
          const col = isDark ? a.dark : a.light, onCol = isDark ? a.onDark : a.onLight;
          return `<button type="button" class="ac-swatch" role="radio" aria-checked="${APAR.accent === a.id}" data-ac="${a.id}" title="${esc(a.name)} (${esc(a.desc)})"><span class="ac-dot" style="background:${col};--sw-on:${onCol}"></span><span>${esc(a.name)}</span></button>`;
        }).join("")}</div></div>
      <div class="set-row top"><label class="set-lbl" for="apScale">Tamaño del texto</label>
        <div>
          <div class="scale-wrap"><input type="range" id="apScale" min="80" max="150" step="5" value="${APAR.textScale}" aria-label="Tamaño del texto en porcentaje"><span class="scale-val" id="apScaleVal">${APAR.textScale} %</span></div>
          <div class="scale-preview" aria-hidden="true"><div class="pv-t">Vista previa de títulos</div><div class="pv-b">Así se lee el texto común en paneles y diálogos.</div><div class="pv-m">Merged_1_Female_Clothing_01.package · 248,4 MB</div></div>
        </div></div>
      <div class="set-row"><div class="set-lbl">Densidad</div><div>${seg("density", "Densidad", [["comfortable", "Cómoda"], ["compact", "Compacta"]], APAR.density)}</div></div>
      <div class="set-row"><div class="set-lbl">Miniaturas de la grilla</div><div>${seg("thumbSize", "Tamaño de las miniaturas", [["sm", "Chico"], ["md", "Mediano"], ["lg", "Grande"]], APAR.thumbSize)}</div></div>
      <div class="set-row"><div class="set-lbl">Letra de los títulos</div><div>${seg("titleFont", "Letra de los títulos", [["century", "Century"], ["segoe", "Segoe UI"]], APAR.titleFont)}</div></div>
      <div class="set-row"><label class="set-lbl" for="apMotion">Movimiento reducido</label>
        <div><label class="toggle"><input type="checkbox" id="apMotion" ${APAR.reduceMotion ? "checked" : ""}>Sin animaciones ni transiciones</label>${sysRM ? '<div class="set-hint">※ Windows ya tiene activada la preferencia de movimiento reducido y Modshelf la respeta.</div>' : ""}</div></div>
    </div></section>`;
}
export function syncSettingsAppearanceUI() {
  const m = $("#modal");
  if (!m || m.dataset.kind !== "settings" || !$("#backdrop").classList.contains("show")) return;
  const isDark = resolveTheme(APAR.theme) === "dark";
  $$("[data-ap]", m).forEach(b => b.setAttribute("aria-checked", String(APAR[b.dataset.ap] === b.dataset.val)));
  $$("[data-ac]", m).forEach(b => {
    const a = ACCENTS.find(x => x.id === b.dataset.ac);
    b.setAttribute("aria-checked", String(APAR.accent === b.dataset.ac));
    const dot = b.querySelector(".ac-dot");
    if (dot && a) { dot.style.background = isDark ? a.dark : a.light; dot.style.setProperty("--sw-on", isDark ? a.onDark : a.onLight); }
  });
  const sc = $("#apScale"), sv = $("#apScaleVal"), mo = $("#apMotion");
  if (sc && +sc.value !== APAR.textScale) sc.value = APAR.textScale;
  if (sv) sv.textContent = APAR.textScale + " %";
  if (mo) mo.checked = !!APAR.reduceMotion;
}
function wireSettingsAppearance(root) {
  const setSeg = (key, val) => {
    APAR[key] = val;
    if (key === "thumbSize") { S.zoom = THUMB_SIZES[val] || 150; const z = $("#zoom"); if (z) z.value = S.zoom; }
    applyAppearance(true); saveAppearance(); syncSettingsAppearanceUI();
  };
  $$("[data-ap]", root).forEach(b => {
    b.onclick = () => setSeg(b.dataset.ap, b.dataset.val);
    b.onkeydown = ev => {
      if (!["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"].includes(ev.key)) return;
      const dir = (ev.key === "ArrowRight" || ev.key === "ArrowDown") ? 1 : -1;
      const grp = $$(`[data-ap="${b.dataset.ap}"]`, root), i = grp.indexOf(b);
      const next = grp[(i + dir + grp.length) % grp.length];
      ev.preventDefault(); next.focus(); setSeg(next.dataset.ap, next.dataset.val);
    };
  });
  const acBtns = $$("[data-ac]", root);
  acBtns.forEach((b, i) => {
    b.onclick = () => { APAR.accent = b.dataset.ac; applyAppearance(false); saveAppearance(); syncSettingsAppearanceUI(); };
    b.onkeydown = ev => {
      if (!["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"].includes(ev.key)) return;
      ev.preventDefault();
      const step = ev.key === "ArrowRight" ? 1 : ev.key === "ArrowLeft" ? -1 : ev.key === "ArrowDown" ? 3 : -3;
      const next = acBtns[(i + step + acBtns.length) % acBtns.length];
      next.focus(); APAR.accent = next.dataset.ac; applyAppearance(false); saveAppearance(); syncSettingsAppearanceUI();
    };
  });
  const sc = $("#apScale", root);
  if (sc) sc.oninput = ev => {
    APAR.textScale = Math.min(150, Math.max(80, +ev.target.value || 100));
    const sv = $("#apScaleVal", root); if (sv) sv.textContent = APAR.textScale + " %";
    applyAppearance(true); saveAppearance();
  };
  const mo = $("#apMotion", root);
  if (mo) mo.onchange = ev => { APAR.reduceMotion = ev.target.checked; applyAppearance(false); saveAppearance(); };
  const rs = $("#apReset", root);
  if (rs) rs.onclick = () => {
    Object.assign(APAR, APAR_DEFAULT);
    S.zoom = THUMB_SIZES[APAR.thumbSize] || 150;
    const z = $("#zoom"); if (z) z.value = S.zoom;
    applyAppearance(true); saveAppearance(); syncSettingsAppearanceUI();
    toast("Apariencia restablecida");
  };
}
function settingsThumbsHTML(s) {
  if (!s) return "";
  const e = SET.est, drive = s.appDrive || "el disco del sistema";
  const size = e ? `Ocupa unos <b>${fmt(e.bytes)}</b> (${e.count.toLocaleString("es")} miniaturas, una por ítem).` : "Calculando cuánto ocuparía…";
  const state = !s.thumbsOnSsd ? (s.thumbsDisk ? `Quedan ${fmt(s.thumbsDisk)} de una copia anterior.` : "")
    : SET.prog || s.copying ? `<span id="thumbProg">${SET.prog ? `Copiando: ${SET.prog[0].toLocaleString("es")} de ${SET.prog[1].toLocaleString("es")} archivos.` : "Copiando…"}</span> Mientras tanto se muestran desde Mods.`
    : e ? `Copiadas ${e.stored.toLocaleString("es")} de ${e.count.toLocaleString("es")} (${fmt(s.thumbsDisk)} en ${drive}).` : `Copia al día (${fmt(s.thumbsDisk)} en ${drive}).`;
  const note = s.appHdd === true ? " El disco del sistema también es mecánico, así que casi no se nota la diferencia." : s.modsHdd === false ? " Mods ya está en un disco sólido, así que casi no se nota la diferencia." : "";
  return `<section class="panel set-sec" aria-label="Rendimiento y caché"><div class="panel-h">Rendimiento</div><div class="set-body">
    <div class="att" style="padding:0;align-items:flex-start"><div style="min-width:0"><div class="t">Copiar las miniaturas a ${esc(drive)}</div>
      <div class="d">Las miniaturas se leen de una copia guardada en ${esc(drive)} y no del disco de Mods. Se nota sobre todo mientras Modshelf está leyendo tu carpeta. ${size} Si un archivo cambia, sus miniaturas se vuelven a copiar solas. Al desactivarla, la copia se borra.${note}</div>
      ${state ? `<div class="d" style="margin-top:6px">${state}</div>` : ""}</div>
      <label class="toggle" style="flex:none"><input type="checkbox" id="setThumbs" ${s.thumbsOnSsd ? "checked" : ""}>Activada</label></div></div></section>`;
}
function wireSettingsThumbs() {
  const cb = $("#setThumbs");
  if (!cb) return;
  cb.onchange = async ev => {
    const on = ev.target.checked; ev.target.disabled = true;
    try {
      const freed = await TAURI.core.invoke("set_thumbs_on_ssd", { on });
      if (on) { SET.prog = [0, 0]; toast("Copiando las miniaturas en segundo plano"); }
      else { SET.prog = null; SET.est = null; toast(freed ? `Copia borrada: se liberaron ${fmt(freed)}` : "Copia desactivada"); }
    } catch (err) { toast("No se pudo cambiar el ajuste: " + err); }
    refreshSettingsThumbs();
  };
}
async function refreshSettingsThumbs() {
  const wrap = $("#setThumbsWrap");
  if (!TAURI || !wrap) return;
  try { SET.sys = await TAURI.core.invoke("get_settings"); wrap.innerHTML = settingsThumbsHTML(SET.sys); wireSettingsThumbs(); } catch {}
}
export async function openSettings() {
  let s = null;
  if (TAURI) {
    try { s = await TAURI.core.invoke("get_settings"); SET.sys = s; }
    catch (e) { toast("No se pudieron leer los ajustes del sistema: " + e); }
  }
  openModal(`<div class="modal-h"><h2>Ajustes</h2><p>Los cambios de apariencia se aplican al momento y quedan guardados.</p></div><div class="modal-b">
   ${appearanceHTML()}
   <div id="setThumbsWrap">${settingsThumbsHTML(s)}</div>
   </div><div class="modal-f"><span></span><button class="btn" data-close>Cerrar</button></div>`, { wide: true, keep: true, kind: "settings" });
  wireSettingsAppearance($("#modal"));
  wireSettingsThumbs();
  if (TAURI && s && !SET.est) {
    TAURI.core.invoke("thumb_estimate").then(x => {
      SET.est = x;
      const wrap = $("#setThumbsWrap");
      if (wrap && SET.sys) { wrap.innerHTML = settingsThumbsHTML(SET.sys); wireSettingsThumbs(); }
    }).catch(() => {});
  }
}
export function wireThumbEvents() {
  if (!TAURI) return;
  TAURI.event.listen("thumbs-progress", ev => {
    SET.prog = ev.payload;
    const el = $("#thumbProg");
    if (el) el.textContent = `Copiando: ${ev.payload[0].toLocaleString("es")} de ${ev.payload[1].toLocaleString("es")} archivos.`;
  });
  TAURI.event.listen("thumbs-done", () => {
    const was = SET.prog; SET.prog = null; SET.est = null;
    if ($("#setThumbsWrap")) refreshSettingsThumbs();
    else if (was && was[1]) toast("Listo: las miniaturas ya se muestran desde la copia");
  });
}

/* ------------------------------ Paleta de comandos ------------------------------ */
const PAL = { items: [], i: 0 };
let palReturn = null;

function palItems(q) {
  q = q.trim().toLowerCase();
  const out = [];
  const acts = [
    ["Ir al centro de control", "", "Alt+1", () => hooks.go?.("home")],
    ["Ir al explorador", "", "Alt+2", () => hooks.go?.("explorer")],
    ["Ir a conflictos", "", "Alt+3", () => hooks.go?.("conflicts")],
    ["Ir a Tray", "", "Alt+4", () => hooks.go?.("tray")],
    ["Ir a Descubrir", "", "Alt+5", () => hooks.go?.("catalog")],
    ["Combinar archivos", "Asistente paso a paso", "Ctrl+M", () => hooks.openWizard?.(), true],
    ["Instalar mods", "Soltá o elegí .zip, .rar, .7z, .package o .ts4script", "Ctrl+I", () => hooks.go?.("install")],
    ["Borrar localthumbcache.package", fmt(S.cacheSize), "", clearCache, true],
    ["Deshacer", S.undo.length ? S.undo.at(-1).label : "Nada para deshacer", "Ctrl+Z", undo],
    ["Volver a escanear Mods", "Lee de nuevo los archivos que cambiaron", "", () => hooks.boot?.(true)],
    ["Cambiar tema claro/oscuro", "", "", () => $("#themeBtn").click()],
  ];
  acts.filter(a => !q || a[0].toLowerCase().includes(q)).forEach(a => out.push({ g: "Acciones", t: a[0], s: a[1], k: a[2], fn: a[3], w: a[4] }));
  [...D.merges.values()].filter(m => !q || m.name.toLowerCase().includes(q)).slice(0, q ? 8 : 5).forEach(m => out.push({ g: "Merges", t: m.name, s: `${m.items.length} ítems, ${fmt(mergeSize(m.id))}`, fn: () => hooks.openMerge?.(m.id) }));
  if (q.length >= 2) {
    [...new Set([...D.items.values()].map(i => i.creator))].filter(c => c.toLowerCase().includes(q)).slice(0, 3).forEach(c => {
      const its = [...D.items.values()].filter(i => i.creator === c && D.merges.get(i.merge)?.items.includes(i.id));
      const top = Object.entries(its.reduce((a, i) => (a[i.merge] = (a[i.merge] || 0) + 1, a), {})).sort((a, b) => b[1] - a[1])[0];
      if (top) out.push({
        g: "Creadores", t: c, s: `${its.length} ítems en ${new Set(its.map(i => i.merge)).size} merges. Abre el que más tiene.`,
        fn: () => { hooks.openMerge?.(top[0]); S.f.creator = c; hooks.renderTools?.(); hooks.renderPills?.(); hooks.renderList?.(); },
      });
    });
    if (q.length >= 3) {
      let n = 0;
      for (const it of D.items.values()) {
        if (n >= 8) break;
        if (D.merges.get(it.merge)?.items.includes(it.id) && (it.name.toLowerCase().includes(q) || it.short.toLowerCase().includes(q))) {
          out.push({ g: "Ítems", t: it.short, s: `${it.creator}, en ${D.merges.get(it.merge).name}`, fn: () => hooks.openMerge?.(it.merge, it.id) });
          n++;
        }
      }
    }
  }
  return out;
}
export function openPalette() {
  if (!$("#palBackdrop").classList.contains("show")) palReturn = document.activeElement;
  $("#palBackdrop").classList.add("show");
  const i = $("#palInput"); i.value = ""; PAL.i = 0; drawPal(); i.focus();
}
export function closePalette(restore = true) {
  const was = $("#palBackdrop").classList.contains("show");
  $("#palBackdrop").classList.remove("show");
  if (was && restore && palReturn && document.contains(palReturn)) palReturn.focus();
  palReturn = null;
}
function drawPal() {
  PAL.items = palItems($("#palInput").value);
  let g = "", html = "";
  PAL.items.forEach((it, i) => {
    if (it.g !== g) { g = it.g; html += `<div class="g">${g}</div>`; }
    html += `<button role="option" data-pi="${i}" class="${i === PAL.i ? "on" : ""}" ${it.w && S.gameOpen ? "disabled" : ""}><span>${esc(it.t)}${it.s ? `<small>${esc(it.s)}</small>` : ""}</span>${it.k ? `<span class="kbd">${it.k}</span>` : ""}</button>`;
  });
  $("#palList").innerHTML = html || '<div class="muted" style="padding:14px">Sin resultados.</div>';
  $$("#palList [data-pi]").forEach(b => b.onclick = () => runPal(+b.dataset.pi));
  $("#palList .on")?.scrollIntoView({ block: "nearest" });
}
function runPal(i) {
  const it = PAL.items[i];
  if (!it) return;
  if (it.w && blocked()) return;
  closePalette(false);
  it.fn();
}
export function wirePalette() {
  $("#palInput").oninput = () => { PAL.i = 0; drawPal(); };
  $("#palInput").onkeydown = e => {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") { e.preventDefault(); closePalette(); return; }
    if (e.key === "ArrowDown" || e.key === "ArrowUp") { e.preventDefault(); PAL.i = Math.max(0, Math.min(PAL.items.length - 1, PAL.i + (e.key === "ArrowDown" ? 1 : -1))); drawPal(); }
    else if (e.key === "Enter") { e.preventDefault(); runPal(PAL.i); }
    else if (e.key === "Escape") closePalette();
    else if (e.key === "Tab") e.preventDefault();
  };
  $("#palBackdrop").addEventListener("mousedown", e => { if (e.target.id === "palBackdrop") closePalette(); });
}
