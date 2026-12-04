/* ============================== Explorador, árbol, grilla e inspector ============================== */
import {
  $, $$, TAURI, CAP, SEGC, AGES, APAR, D, S, store, TRUSE, TS, V,
  fmt, esc, midTrim, plural, meterClass, debounce, dirOf, pkgName,
  itemsOf, mergeSize, inMerge, findFolder, allFolders, itemThumb, thumb, reveal,
  applyGuards, toast, buildFromLibrary, hooks,
} from "./state.js";
import { openRemove, openWizard, openMove, openExtract, PD, pdStart } from "./ops.js";
import { open3D, open3DObject } from "./viewer3d.js";

export function resetFilters() {
  S.f = { q: "", cat: "", creator: "", age: "", seg: null, conf: false, tray: "" };
}
export function openMerge(id, selectItem) {
  S.loc = { type: "merge", id };
  resetFilters();
  S.sel.clear();
  S.active = selectItem || null;
  if (selectItem) S.sel.add(selectItem);
  const m = D.merges.get(id);
  let p = "";
  m.folder.split("/").forEach(seg => { p = p ? p + "/" + seg : seg; const f = findFolder(p); if (f) f.open = true; });
  hooks.go?.("explorer");
  if (selectItem) scrollToItem(selectItem);
}
export function openFolder(path) {
  S.loc = { type: "folder", path };
  resetFilters();
  S.sel.clear();
  S.active = null;
  const f = findFolder(path);
  if (f) f.open = true;
  if (S.view === "explorer" && $("#ex")) {
    renderTree();
    renderLocation();
    $("#scroll").scrollTop = 0;
  } else hooks.go?.("explorer");
}

let RSZ = null;
export function renderExplorer() {
  $("#view").innerHTML = `<div class="ex ${S.showInsp ? "" : "no-insp"}" id="ex">
   <aside class="tree-pane"><div class="tree-head"><div class="row"><span>Carpeta Mods</span><label class="toggle"><input type="checkbox" id="onlyMerges" ${S.onlyMerges ? "checked" : ""}>Solo merges</label></div><input class="input" id="treeQ" placeholder="Filtrar carpetas o archivos" value="${esc(S.treeQ)}" aria-label="Filtrar el árbol"></div><div class="tree" id="tree" role="tree"></div></aside>
   <section class="center"><div class="ex-head" id="exHead"></div><div id="exTools"></div><div class="pills" id="pills"></div><div class="scroll" id="scroll"><div class="spacer" id="spacer"><div class="vwin" id="vwin" role="listbox" aria-multiselectable="true" aria-label="Ítems del merge"></div></div></div></section>
   <aside class="insp" id="insp" aria-label="Detalle"></aside></div>`;
  $("#treeQ").oninput = debounce(e => { S.treeQ = e.target.value; renderTree(); }, 120);
  $("#onlyMerges").onchange = e => { S.onlyMerges = e.target.checked; renderTree(); };
  renderTree();
  renderLocation();
  const sc = $("#scroll");
  sc.onscroll = () => requestAnimationFrame(drawVisible);
  RSZ?.disconnect();
  RSZ = new ResizeObserver(() => { layout(); drawVisible(); });
  RSZ.observe(sc);
  wireGrid();
}

/* ------------------------------ Árbol ------------------------------ */
function splitName(s, tail) {
  const t = s.slice(-tail), h = s.slice(0, -tail);
  return `<span class="nm split"><span class="h">${esc(h)}</span><span class="t">${esc(t)}</span></span>`;
}
function treeHTML(node, depth = 0) {
  const q = S.treeQ.toLowerCase();
  let html = "";
  for (const c of node.children) {
    if (c.type === "folder") {
      const inner = treeHTML(c, depth + 1), match = !q || c.name.toLowerCase().includes(q);
      if (q && !inner && !match) continue;
      if (S.onlyMerges && !inner) continue;
      const open = c.open || !!q, path = c.path.join("/");
      html += `<div class="tn ${open ? "open" : ""} ${S.loc.type === "folder" && S.loc.path === path ? "on" : ""}" data-folder="${esc(path)}" role="treeitem" aria-expanded="${open}" tabindex="0" style="padding-left:${4 + depth * 12}px"><svg class="chev" viewBox="0 0 10 10"><path d="M3 2l4 3-4 3" fill="none" stroke="currentColor" stroke-width="1.5"/></svg><svg width="15" height="13" viewBox="0 0 16 14"><path d="M1 3a1 1 0 0 1 1-1h4l2 2h6a1 1 0 0 1 1 1v7a1 1 0 0 1-1 1H2a1 1 0 0 1-1-1z" fill="var(--amber)" opacity=".7"/></svg><span class="nm">${esc(c.name)}</span></div>${open ? inner : ""}`;
    } else if (c.type === "merge") {
      const m = D.merges.get(c.id);
      if (q && !m.name.toLowerCase().includes(q)) continue;
      const sz = mergeSize(c.id), hasCf = m.items.some(id => D.items.get(id).conflict);
      html += `<div class="tn merge ${S.loc.type === "merge" && S.loc.id === c.id ? "on" : ""}" data-merge="${esc(c.id)}" role="treeitem" tabindex="0" title="${esc(m.name)}: ${m.items.length} ítems, ${fmt(sz)}" style="padding-left:${16 + depth * 12}px"><svg width="13" height="13" viewBox="0 0 14 14"><rect x="1" y="3" width="10" height="10" rx="2" fill="var(--purple)" opacity=".35"/><rect x="3" y="1" width="10" height="10" rx="2" fill="var(--purple)"/></svg>${splitName(m.name.replace(/\.package$/i, "").replace(/^Merged_/, ""), 3)}${hasCf ? '<span class="cf" title="Tiene conflictos"></span>' : ""}<span class="meta">${m.items.length}</span><span class="mini" style="left:${30 + depth * 12}px"><i class="${meterClass(sz)}" style="width:${Math.min(100, sz / CAP * 100)}%"></i></span></div>`;
    } else if (!S.onlyMerges) {
      const f = D.files.get(c.id);
      if (q && !f.name.toLowerCase().includes(q)) continue;
      html += `<div class="tn" data-file="${c.id}" role="treeitem" tabindex="0" title="${esc(f.name)}" style="padding-left:${16 + depth * 12}px"><svg width="12" height="13" viewBox="0 0 12 14"><rect x="1" y="1" width="10" height="12" rx="2" fill="none" stroke="${f.type === "ts4script" ? "var(--blue)" : "var(--text-muted)"}" stroke-width="1.4"/></svg>${splitName(f.name.replace(/\.package$/, ""), 8)}<span class="meta">${fmt(f.size)}</span></div>`;
    }
  }
  return html;
}
export function renderTree() {
  const t = $("#tree");
  if (!t || !D.root) return;
  t.innerHTML = treeHTML(D.root) || `<div class="muted" style="padding:14px;font-size:.94rem">Nada coincide con "${esc(S.treeQ)}".</div>`;
}
function treeActivate(el) {
  if (el.dataset.folder) {
    const f = findFolder(el.dataset.folder);
    if (S.loc.type === "folder" && S.loc.path === el.dataset.folder) { f.open = !f.open; renderTree(); }
    else { f.open = true; openFolder(el.dataset.folder); }
  } else if (el.dataset.merge) {
    S.loc = { type: "merge", id: el.dataset.merge };
    resetFilters(); S.sel.clear(); S.active = null;
    renderTree();
    $("#scroll").scrollTop = 0;
    renderLocation();
  } else if (el.dataset.file) {
    const f = D.files.get(el.dataset.file);
    openFolder(f.folder);
  }
}
export function wireTreeEvents() {
  document.addEventListener("click", e => {
    const el = e.target.closest("#tree .tn");
    if (!el) return;
    if (e.target.closest(".chev") && el.dataset.folder) { const f = findFolder(el.dataset.folder); f.open = !f.open; renderTree(); return; }
    treeActivate(el);
  });
  document.addEventListener("keydown", e => {
    const el = e.target.closest?.("#tree .tn");
    if (!el) return;
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault(); treeActivate(el);
      requestAnimationFrame(() => {
        const attr = el.dataset.folder ? "folder" : el.dataset.merge ? "merge" : "file";
        const val = el.dataset.folder || el.dataset.merge || el.dataset.file;
        const same = $(`#tree [data-${attr}="${CSS.escape(val)}"]`);
        same && same.focus();
      });
    }
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const all = $$("#tree .tn"), i = all.indexOf(el);
      all[Math.max(0, Math.min(all.length - 1, i + (e.key === "ArrowDown" ? 1 : -1)))].focus();
    }
    if ((e.key === "ArrowRight" || e.key === "ArrowLeft") && el.dataset.folder) {
      const f = findFolder(el.dataset.folder);
      f.open = e.key === "ArrowRight";
      const p = el.dataset.folder;
      renderTree();
      $(`#tree [data-folder="${CSS.escape(p)}"]`).focus();
    }
  });
}

/* ------------------------------ Ubicación actual ------------------------------ */
export function renderLocation() {
  if (S.loc.type === "merge" && !D.merges.has(S.loc.id)) S.loc = { type: "folder", path: "Mods" };
  if (S.loc.type === "folder" && !findFolder(S.loc.path)) S.loc = { type: "folder", path: "Mods" };
  const here = id => S.loc.type === "merge" && D.items.get(id)?.merge === S.loc.id && inMerge(id);
  S.sel = new Set([...S.sel].filter(here));
  if (S.active && !here(S.active)) S.active = null;
  if (S.anchor && !here(S.anchor)) S.anchor = null;
  renderHead(); renderTools(); renderPills(); renderList(); renderInsp(); applyGuards($("#view"));
}
function crumbs(path) {
  const parts = path.split("/");
  return parts.map((p, i) => `<button data-crumb="${esc(parts.slice(0, i + 1).join("/"))}">${esc(p)}</button>`).join("<span>/</span>");
}
function renderHead() {
  const h = $("#exHead");
  if (S.loc.type === "folder") {
    const f = findFolder(S.loc.path), ms = f.children.filter(c => c.type === "merge"), fs = f.children.filter(c => c.type === "file"), sub = f.children.filter(c => c.type === "folder");
    const pr = fs.filter(x => D.files.get(x.id).partial).length;
    h.innerHTML = `<div class="crumbs">${crumbs(S.loc.path)}</div><div class="titlerow"><h2 style="font-family:var(--font-sans)">${esc(f.name)}</h2>${store.L ? '<button class="btn" id="hRevealF">Mostrar en el Explorador</button>' : ""}<button class="btn" data-write data-real id="hCombineLoose">Combinar sueltos de esta carpeta</button></div><div class="facts"><span><b>${sub.length}</b> carpetas</span><span><b>${ms.length}</b> merges</span><span><b>${fs.length - pr}</b> archivos sin ítems</span>${pr ? `<span><b>${pr}</b> todavía leyéndose</span>` : ""}</div>`;
    if ($("#hRevealF")) $("#hRevealF").onclick = () => reveal(S.loc.path.split("/").slice(1).join("\\") || ".");
    $("#hCombineLoose").onclick = () => openWizard({ picked: fs.map(x => x.id).filter(id => D.files.get(id).type === "package"), folder: S.loc.path });
  } else {
    const m = D.merges.get(S.loc.id), its = itemsOf(S.loc.id), sz = mergeSize(S.loc.id), cf = its.filter(i => i.conflict).length;
    h.innerHTML = `<div class="crumbs">${crumbs(m.folder)}</div>
     <div class="titlerow"><h2 title="${esc(m.name)}">${esc(m.name)}</h2>${cf ? `<button class="tag red" id="hConf">${plural(cf, "conflicto", "conflictos")}</button>` : ""}
      <button class="btn" id="hReveal">Mostrar en el Explorador</button><button class="btn" data-write data-real id="hAdd">Agregar archivos</button><button class="icon-btn" id="hInsp" aria-label="${S.showInsp ? "Ocultar" : "Mostrar"} detalle" title="${S.showInsp ? "Ocultar" : "Mostrar"} panel de detalle"><svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5"><rect x="2" y="2" width="12" height="12" rx="2"/><path d="M10 2v12"/></svg></button></div>
     <div class="facts"><span><b>${its.length}</b> ítems</span>${store.TR ? (() => { const u = its.filter(i => !TRUSE.has(i.id)).length; return `<span title="Tray no incluye las familias de tus partidas guardadas"><b>${u}</b> sin usar en Tray</span>`; })() : ""}<span><b>${new Set(its.map(i => i.creator)).size}</b> creadores</span><span><b>${fmt(sz)}</b> en disco</span>${m.merged ? '<span class="tag purple">Merge</span>' : '<span class="tag">Package</span>'}${m.loose ? `<span>${m.loose.toLocaleString("es")} recursos sin ítem (tuning, textos)</span>` : ""}</div>
     <div class="cap"><div class="meter"><i class="${meterClass(sz)}" style="width:${Math.min(100, sz / CAP * 100)}%"></i></div><span>${sz <= CAP ? `Quedan ${fmt(CAP - sz)} hasta el tamaño recomendado (500 MB)` : `Superó el tamaño recomendado por ${fmt(sz - CAP)}: conviene dividirlo`}</span></div>
     ${its.length ? `<div class="compo"><div class="compo-top"><span>Qué ocupa este archivo. Hacé clic en una franja para filtrar.</span><div class="seg-switch" role="group" aria-label="Agrupar barra"><button data-segby="creator" class="${S.segBy === "creator" ? "on" : ""}">Por creador</button><button data-segby="cat" class="${S.segBy === "cat" ? "on" : ""}">Por categoría</button></div></div><div class="bar" id="bar"></div></div>` : ""}`;
    renderBar();
    $("#hAdd").onclick = () => openWizard({ target: "existing", mergeId: S.loc.id });
    $("#hReveal").onclick = () => reveal(m.rel);
    if ($("#hConf")) $("#hConf").onclick = () => { const c = D.conflicts.find(c => c.packages.includes(m.p)); if (c) S.conf = c.id; hooks.go?.("conflicts"); };
    $("#hInsp").onclick = () => { S.showInsp = !S.showInsp; $("#ex").classList.toggle("no-insp", !S.showInsp); renderHead(); layout(); drawVisible(); };
    $$("[data-segby]", h).forEach(b => b.onclick = () => { S.segBy = b.dataset.segby; S.f.seg = null; $$("[data-segby]", h).forEach(x => x.classList.toggle("on", x === b)); renderBar(); renderPills(); renderList(true); });
  }
  $$("[data-crumb]", h).forEach(b => b.onclick = () => b.dataset.crumb === "Mods" ? openFolder("Mods") : openFolder(b.dataset.crumb));
}
function renderBar() {
  if (!$("#bar")) return;
  const its = itemsOf(S.loc.id), total = its.reduce((a, b) => a + b.size, 0) || 1, g = {};
  its.forEach(i => g[i[S.segBy]] = (g[i[S.segBy]] || 0) + i.size);
  const entries = Object.entries(g).sort((a, b) => b[1] - a[1]), big = entries.filter(e => e[1] / total >= 0.03), small = entries.filter(e => e[1] / total < 0.03);
  if (small.length) big.push(["Otros", small.reduce((a, b) => a + b[1], 0), small.map(s => s[0])]);
  const bar = $("#bar");
  bar.className = "bar" + (S.f.seg ? " filtering" : "");
  bar.innerHTML = big.map(([k, v], i) => `<button class="${S.f.seg && S.f.seg.label === k ? "on" : ""}" style="flex-grow:${v};background:${k === "Otros" ? "#64748b" : SEGC[i % SEGC.length]}" data-seg="${esc(k)}" title="${esc(k)}: ${fmt(v)} (${Math.round(v / total * 100)} %)">${v / total > 0.08 ? `${esc(k)} ${Math.round(v / total * 100)} %` : ""}</button>`).join("");
  $$("button", bar).forEach((b, i) => b.onclick = () => {
    const [k, , members] = big[i];
    S.f.seg = S.f.seg && S.f.seg.label === k ? null : { label: k, by: S.segBy, values: members || [k] };
    renderBar(); renderPills(); renderList(true);
  });
}
export function renderTools() {
  const t = $("#exTools");
  if (!t) return;
  if (S.loc.type !== "merge") { t.innerHTML = ""; return; }
  const its = itemsOf(S.loc.id), uniq = k => [...new Set(its.map(i => i[k]))].sort((a, b) => a.localeCompare(b));
  const ages = [...new Set(its.flatMap(i => i.ages))], cats = uniq("cat"), creators = uniq("creator"), hasConf = its.some(i => i.conflict);
  if (S.f.cat && !cats.includes(S.f.cat)) S.f.cat = "";
  if (S.f.creator && !creators.includes(S.f.creator)) S.f.creator = "";
  if (S.f.age && !ages.includes(S.f.age)) S.f.age = "";
  if (S.f.conf && !hasConf) S.f.conf = false;
  if (S.f.seg && !its.some(i => S.f.seg.values.includes(i[S.f.seg.by]))) S.f.seg = null;
  t.innerHTML = `<div class="tools"><div class="search"><input class="input" id="q" placeholder="Buscar por nombre, creador o clave TGI" value="${esc(S.f.q)}" aria-label="Buscar en este merge"><span class="kbd">Ctrl+F</span></div>
   <select class="select" id="fCat" aria-label="Categoría"><option value="">Todas las categorías</option>${cats.map(c => `<option ${S.f.cat === c ? "selected" : ""}>${esc(c)}</option>`).join("")}</select>
   <select class="select" id="fCreator" aria-label="Creador"><option value="">Todos los creadores</option>${creators.map(c => `<option ${S.f.creator === c ? "selected" : ""}>${esc(c)}</option>`).join("")}</select>
   ${ages.length ? `<select class="select" id="fAge" aria-label="Edad"><option value="">Todas las edades</option>${AGES.filter(a => ages.includes(a)).map(a => `<option ${S.f.age === a ? "selected" : ""}>${a}</option>`).join("")}</select>` : ""}
   <select class="select" id="sort" aria-label="Ordenar"><option value="name">Nombre</option><option value="creator">Creador</option><option value="size">Tamaño</option><option value="sw">Swatches</option><option value="date">Más nuevos</option></select>
   ${store.TR ? `<select class="select" id="fTray" aria-label="Uso en Tray" title="Tray no incluye las familias de tus partidas guardadas: lo que no aparece en Tray puede estar en uso igual."><option value="">Uso en Tray: todos</option><option value="unused" ${S.f.tray === "unused" ? "selected" : ""}>Sin usar en Tray</option><option value="used" ${S.f.tray === "used" ? "selected" : ""}>Usados en Tray</option></select>` : ""}
   ${hasConf ? `<label class="toggle"><input type="checkbox" id="fConf" ${S.f.conf ? "checked" : ""}>Solo conflictos</label>` : ""}
   <label class="zoom" title="Tamaño de las miniaturas"><svg width="12" height="12" viewBox="0 0 12 12"><rect x="1" y="1" width="4" height="4" fill="currentColor"/><rect x="7" y="1" width="4" height="4" fill="currentColor"/><rect x="1" y="7" width="4" height="4" fill="currentColor"/><rect x="7" y="7" width="4" height="4" fill="currentColor"/></svg><input type="range" id="zoom" min="110" max="240" step="10" value="${S.zoom}" aria-label="Tamaño de las miniaturas" ${S.mode === "list" ? "disabled" : ""}></label>
   <div class="vt" role="group" aria-label="Vista"><button data-mode="grid" class="${S.mode === "grid" ? "on" : ""}" aria-label="Grilla" aria-pressed="${S.mode === "grid"}" title="Grilla"><svg width="14" height="14" viewBox="0 0 14 14"><rect x="1" y="1" width="5" height="5" rx="1" fill="currentColor"/><rect x="8" y="1" width="5" height="5" rx="1" fill="currentColor"/><rect x="1" y="8" width="5" height="5" rx="1" fill="currentColor"/><rect x="8" y="8" width="5" height="5" rx="1" fill="currentColor"/></svg></button><button data-mode="list" class="${S.mode === "list" ? "on" : ""}" aria-label="Lista" aria-pressed="${S.mode === "list"}" title="Lista"><svg width="14" height="14" viewBox="0 0 14 14"><path d="M1 3h12M1 7h12M1 11h12" stroke="currentColor" stroke-width="1.8"/></svg></button></div></div>`;
  $("#sort").value = S.sort || "name";
  const refilter = () => { renderPills(); renderList(true); };
  $("#q").oninput = debounce(e => { S.f.q = e.target.value; refilter(); }, 90);
  $("#fCat").onchange = e => { S.f.cat = e.target.value; refilter(); };
  $("#fCreator").onchange = e => { S.f.creator = e.target.value; refilter(); };
  if ($("#fAge")) $("#fAge").onchange = e => { S.f.age = e.target.value; refilter(); };
  if ($("#fConf")) $("#fConf").onchange = e => { S.f.conf = e.target.checked; refilter(); };
  if ($("#fTray")) $("#fTray").onchange = e => { S.f.tray = e.target.value; refilter(); };
  $("#sort").onchange = e => { S.sort = e.target.value; renderList(true); };
  $("#zoom").oninput = e => { S.zoom = +e.target.value; layout(); drawVisible(); };
  $$("[data-mode]", t).forEach(b => b.onclick = () => {
    S.mode = b.dataset.mode;
    $$("[data-mode]", t).forEach(x => { x.classList.toggle("on", x === b); x.setAttribute("aria-pressed", x === b); });
    $("#zoom").disabled = S.mode === "list";
    renderList(true);
  });
}
function syncFilterControls() {
  const q = $("#q"); if (q && q.value !== S.f.q) q.value = S.f.q;
  ["cat", "creator", "age", "tray"].forEach(x => { const el = $("#f" + x[0].toUpperCase() + x.slice(1)); if (el) el.value = S.f[x] || ""; });
  const c = $("#fConf"); if (c) c.checked = S.f.conf;
}
export function renderPills() {
  const p = $("#pills"); if (!p) return;
  const f = S.f, out = [];
  if (f.q) out.push(["q", `Texto: “${f.q}”`]);
  if (f.cat) out.push(["cat", f.cat]);
  if (f.creator) out.push(["creator", `Creador: ${f.creator}`]);
  if (f.age) out.push(["age", f.age]);
  if (f.conf) out.push(["conf", "Solo conflictos"]);
  if (f.tray) out.push(["tray", f.tray === "unused" ? "Sin usar en Tray" : "Usados en Tray"]);
  if (f.seg) out.push(["seg", `${f.seg.by === "creator" ? "Creador" : "Categoría"}: ${f.seg.label}`]);
  p.innerHTML = out.map(([k, l]) => `<span class="fpill">${esc(l)}<button data-unf="${k}" aria-label="Quitar filtro ${esc(l)}">✕</button></span>`).join("") + (out.length > 1 ? `<button class="link" data-unf="all">Quitar todos</button>` : "");
  $$("[data-unf]", p).forEach(b => b.onclick = () => {
    const k = b.dataset.unf;
    if (k === "all") resetFilters(); else S.f[k] = k === "seg" ? null : k === "conf" ? false : "";
    syncFilterControls();
    if (S.loc.type === "merge") renderBar();
    renderPills(); renderList(true);
  });
}

/* ------------------------------ Lista virtualizada ------------------------------ */
function filtered() {
  if (S.loc.type !== "merge") return [];
  const f = S.f, q = f.q.toLowerCase();
  const v = itemsOf(S.loc.id).filter(i => (!f.cat || i.cat === f.cat) && (!f.creator || i.creator === f.creator) && (!f.age || i.ages.includes(f.age)) && (!f.conf || i.conflict) && (!f.tray || !store.TR || (f.tray === "unused") === !TRUSE.has(i.id)) && (!f.seg || f.seg.values.includes(i[f.seg.by])) && (!q || i.name.toLowerCase().includes(q) || i.creator.toLowerCase().includes(q) || i.tgi.toLowerCase().includes(q)));
  const k = S.sort || "name";
  v.sort((a, b) => k === "size" ? b.size - a.size : k === "sw" ? b.sw - a.sw : k === "date" ? b.date.localeCompare(a.date) : String(a[k]).localeCompare(String(b[k])));
  return v;
}
export function renderList(resetScroll) {
  const sc = $("#scroll"); if (!sc) return;
  if (resetScroll) sc.scrollTop = 0;
  if (S.loc.type === "folder") { renderFolderContent(); return; }
  V.list = filtered();
  if (!V.list.length) {
    $("#spacer").style.height = "auto"; $("#lhead")?.remove(); $("#vwin").style.transform = ""; $("#vwin").style.gridTemplateColumns = "1fr";
    const any = itemsOf(S.loc.id).length;
    $("#vwin").innerHTML = `<div class="empty"><div><h3>${any ? "Ningún ítem coincide con los filtros" : "Este merge está vacío"}</h3><p>${any ? "Probá con otro texto o quitá algún filtro." : "Agregale archivos con “Agregar archivos”, o deshacé el último cambio con Ctrl+Z."}</p>${any ? '<button class="btn" id="clearF">Quitar filtros</button>' : ""}</div></div>`;
    const c = $("#clearF");
    if (c) c.onclick = () => { resetFilters(); syncFilterControls(); renderBar(); renderPills(); renderList(true); };
    updateSelbar();
    return;
  }
  layout(); drawVisible(); updateSelbar();
}
export function layout() {
  const sc = $("#scroll");
  if (!sc || S.loc.type !== "merge" || !V.list.length) return;
  const w = sc.clientWidth - 36, compact = APAR.density === "compact", scale = (APAR.textScale || 100) / 100;
  V.gap = compact ? 8 : 12; V.head = compact ? 26 : 30;
  if (S.mode === "grid") {
    V.cols = Math.max(1, Math.floor((w + V.gap) / (S.zoom + V.gap)));
    const cardW = (w - (V.cols - 1) * V.gap) / V.cols, capH = Math.round((compact ? 58 : 66) * Math.max(1, scale));
    V.rowH = Math.round(cardW + capH) + V.gap;
  } else {
    V.cols = 1;
    V.rowH = Math.round((compact ? 38 : 46) * Math.max(1, scale * 0.92));
    document.documentElement.style.setProperty("--list-row-h", V.rowH + "px");
  }
  V.rows = Math.ceil(V.list.length / V.cols);
  $("#spacer").style.height = (V.rows * V.rowH + (S.mode === "list" ? V.head : 0)) + "px";
}
function cardHTML(i) {
  const sel = S.sel.has(i.id);
  return `<div class="card ${sel ? "sel" : ""} ${S.active === i.id ? "active" : ""}" data-id="${esc(i.id)}" tabindex="0" draggable="false" role="option" aria-selected="${sel}" style="height:${V.rowH - V.gap}px">
   <div class="th">${itemThumb(i)}</div><span class="chk" data-chk></span>${i.conflict ? '<span class="badge cf">Conflicto</span>' : ""}
   <div class="cap2"><div class="n" title="${esc(i.name)}">${esc(i.short)}</div><div class="c">${esc(i.creator)}</div><div class="sws">${i.colors.slice(0, 5).map(c => `<i style="background:${c}"></i>`).join("")}${i.sw > 5 ? `<span>+${i.sw - 5}</span>` : ""}</div></div></div>`;
}
function rowHTML(i, n) {
  const sel = S.sel.has(i.id);
  return `<div class="lrow ${sel ? "sel" : ""}" data-id="${esc(i.id)}" tabindex="0" draggable="false" role="option" aria-selected="${sel}"><span class="muted" style="font-size:.86rem;text-align:right">${n + 1}</span><div class="th">${itemThumb(i)}</div><div style="min-width:0"><div class="nm" title="${esc(i.name)}">${esc(i.name)}</div><div class="sws" style="margin-top:2px">${i.colors.slice(0, 5).map(c => `<i style="background:${c}"></i>`).join("")}${i.sw > 5 ? `<span>+${i.sw - 5}</span>` : ""}${i.conflict ? '<span class="tag red" style="font-size:.76rem;margin-left:6px">conflicto</span>' : ""}</div></div><span class="s">${esc(i.cat)}</span><span class="s" style="color:var(--accent)">${esc(i.creator)}</span><span class="r">${i.sw}</span><span class="r">${fmt(i.size)}</span></div>`;
}
export function drawVisible() {
  const sc = $("#scroll"), vw = $("#vwin");
  if (!sc || S.loc.type !== "merge" || !V.list.length) return;
  const focused = document.activeElement?.closest?.("#vwin [data-id]")?.dataset.id;
  const head = S.mode === "list" ? V.head : 0, top = Math.max(0, sc.scrollTop - 12 - head), h = sc.clientHeight;
  const first = Math.max(0, Math.floor(top / V.rowH) - 2), last = Math.min(V.rows, Math.ceil((top + h) / V.rowH) + 2);
  const slice = V.list.slice(first * V.cols, last * V.cols);
  vw.style.gridTemplateColumns = S.mode === "grid" ? `repeat(${V.cols},minmax(0,1fr))` : "1fr";
  vw.style.gap = S.mode === "grid" ? V.gap + "px" : "0";
  vw.style.transform = `translateY(${first * V.rowH + head}px)`;
  vw.innerHTML = slice.map((it, k) => S.mode === "grid" ? cardHTML(it) : rowHTML(it, first + k)).join("");
  let lh = $("#lhead");
  if (S.mode === "list") {
    if (!lh) {
      lh = document.createElement("div"); lh.id = "lhead"; lh.className = "lrow lhead";
      lh.innerHTML = '<span></span><span><input type="checkbox" id="selAllVis" aria-label="Seleccionar todo lo visible" title="Seleccionar todo lo visible (Ctrl+A)"></span><span>Nombre interno</span><span>Categoría</span><span>Creador</span><span class="r">Swatches</span><span class="r">Tamaño</span>';
      $("#spacer").prepend(lh);
    }
  } else if (lh) lh.remove();
  const sa = $("#selAllVis");
  if (sa) {
    sa.checked = V.list.length > 0 && V.list.every(i => S.sel.has(i.id));
    sa.onchange = () => { S.sel = sa.checked ? new Set(V.list.map(i => i.id)) : new Set(); paintSel(); renderInsp(); };
  }
  vw.classList.toggle("selecting", S.sel.size > 0);
  if (focused) { const el = vw.querySelector(`[data-id="${CSS.escape(focused)}"]`); if (el) el.focus({ preventScroll: true }); }
}
export function paintSel() {
  $$("#vwin [data-id]").forEach(el => {
    const s = S.sel.has(el.dataset.id);
    el.classList.toggle("sel", s); el.setAttribute("aria-selected", s); el.classList.toggle("active", S.active === el.dataset.id);
  });
  $("#vwin")?.classList.toggle("selecting", S.sel.size > 0);
  const sa = $("#selAllVis"); if (sa) sa.checked = V.list.length > 0 && V.list.every(i => S.sel.has(i.id));
  updateSelbar();
}
function selectFromEvent(id, e) {
  const ids = V.list.map(i => i.id);
  if (e.shiftKey && S.anchor && ids.includes(S.anchor)) {
    const a = ids.indexOf(S.anchor), b = ids.indexOf(id);
    if (!(e.ctrlKey || e.metaKey)) S.sel.clear();
    ids.slice(Math.min(a, b), Math.max(a, b) + 1).forEach(x => S.sel.add(x));
  } else if (e.ctrlKey || e.metaKey || e.target.closest?.("[data-chk]")) {
    S.sel.has(id) ? S.sel.delete(id) : S.sel.add(id);
    S.anchor = id;
  } else { S.sel = new Set([id]); S.anchor = id; }
  S.active = id; paintSel(); renderInsp();
}
function wireGrid() {
  const vw = $("#vwin");
  vw.addEventListener("pointerdown", e => pdStart(e));
  vw.addEventListener("click", e => { if (PD.suppress) return; const el = e.target.closest("[data-id]"); if (el && !el.classList.contains("lhead")) selectFromEvent(el.dataset.id, e); });
  vw.addEventListener("keydown", e => { const el = e.target.closest("[data-id]"); if (!el) return; if (e.key === "Enter" || e.key === " ") { e.preventDefault(); selectFromEvent(el.dataset.id, e); } });
}
function scrollToItem(id) {
  requestAnimationFrame(() => {
    const idx = V.list.findIndex(i => i.id === id), sc = $("#scroll");
    if (idx < 0 || !sc) return;
    const row = Math.floor(idx / V.cols), y = row * V.rowH;
    if (y < sc.scrollTop || y + V.rowH > sc.scrollTop + sc.clientHeight) sc.scrollTop = Math.max(0, y - sc.clientHeight / 3);
    drawVisible();
    const el = $(`#vwin [data-id="${CSS.escape(id)}"]`);
    el && el.focus({ preventScroll: true });
  });
}

/* ------------------------------ Contenido de carpeta ------------------------------ */
function renderFolderContent() {
  const f = findFolder(S.loc.path);
  $("#spacer").style.height = "auto";
  const vw = $("#vwin"); vw.style.transform = ""; vw.style.gridTemplateColumns = "1fr"; vw.style.gap = "0"; $("#lhead")?.remove();
  const sub = f.children.filter(c => c.type === "folder"), ms = f.children.filter(c => c.type === "merge"), fs = f.children.filter(c => c.type === "file");
  wantDetails(fs.map(c => D.files.get(c.id)).filter(x => x.partial).map(x => x.rel));
  vw.innerHTML = `${sub.length ? `<div class="panel" style="margin-bottom:12px"><div class="panel-h">Carpetas</div>${sub.map(s => `<div class="prow" style="grid-template-columns:1fr auto"><span>${esc(s.name)}</span><button class="btn sm" data-sub="${esc(s.path.join("/"))}">Abrir</button></div>`).join("")}</div>` : ""}
   ${ms.length ? `<div class="panel" style="margin-bottom:12px"><div class="panel-h">Archivos con ítems</div>${ms.map(c => { const m = D.merges.get(c.id), sz = mergeSize(c.id); return `<div class="prow"><span class="nm" title="${esc(m.name)}">${esc(m.name)} <span class="muted">· ${m.items.length} ítems</span></span><div class="meter"><i class="${meterClass(sz)}" style="width:${Math.min(100, sz / CAP * 100)}%"></i></div><span class="mono muted" style="text-align:right">${fmt(sz)}</span><button class="btn sm" data-om="${c.id}">Abrir</button></div>`; }).join("")}</div>` : ""}
   ${fs.length ? `<div class="panel"><div class="panel-h">${fs.some(c => D.files.get(c.id).partial) ? "Archivos (los que dicen “Leyendo ítems…” se leen primero porque abriste esta carpeta)" : "Scripts y archivos sin ítems de CAS u objetos"}</div>${fs.map(c => { const x = D.files.get(c.id); return `<div class="prow" style="grid-template-columns:1fr auto 72px"><span class="nm">${esc(x.name)}</span>${x.partial ? '<span class="tag">Leyendo ítems…</span>' : x.error ? `<span class="tag red" title="${esc(x.error)}">Dañado</span>` : x.type === "ts4script" ? (x.depth > store.L.scriptMaxDepth ? '<span class="tag red">Script demasiado profundo</span>' : '<span class="tag blue">Script · no combinable</span>') : '<span class="tag">Package</span>'}<span class="mono muted" style="text-align:right">${fmt(x.size)}</span></div>`; }).join("")}</div>` : ""}
   ${!sub.length && !ms.length && !fs.length ? '<div class="empty"><h3>Carpeta vacía</h3></div>' : ""}`;
  $$("[data-sub]", vw).forEach(b => b.onclick = () => openFolder(b.dataset.sub));
  $$("[data-om]", vw).forEach(b => b.onclick = () => { S.loc = { type: "merge", id: b.dataset.om }; resetFilters(); renderTree(); $("#scroll").scrollTop = 0; renderLocation(); });
}

/* ------------------------------ Inspector ------------------------------ */
export function renderInsp() {
  const el = $("#insp"); if (!el) return;
  if (S.loc.type !== "merge") { el.innerHTML = `<div class="insp-h">Detalle</div><div class="insp-b muted" style="font-size:.94rem">Elegí un merge en el árbol para ver sus ítems.</div>`; return; }
  const sel = [...S.sel].map(id => D.items.get(id)).filter(Boolean);
  if (sel.length > 1) {
    const sz = sel.reduce((a, b) => a + b.size, 0);
    el.innerHTML = `<div class="insp-h">${plural(sel.length, "ítem seleccionado", "ítems seleccionados")}</div><div class="insp-b"><div class="mosaic">${sel.slice(0, 9).map(i => `<div>${itemThumb(i)}</div>`).join("")}</div><dl class="dl"><dt>Tamaño total</dt><dd>${fmt(sz)}</dd><dt>Recursos</dt><dd>${sel.reduce((a, b) => a + b.res, 0)}</dd><dt>Creadores</dt><dd>${new Set(sel.map(i => i.creator)).size}</dd></dl><div class="stack-v"><button class="btn" data-write data-real data-act="move">Mover a otro merge…</button><button class="btn" data-write data-real data-act="extract">Extraer como .package suelto</button><button class="btn danger" data-write data-real data-act="remove">Quitar del merge</button></div></div>`;
    wireInspActs(el); applyGuards(el); return;
  }
  const it = D.items.get(S.active) && D.items.get(S.active).merge === S.loc.id ? D.items.get(S.active) : null;
  if (!it) {
    const its = itemsOf(S.loc.id);
    el.innerHTML = `<div class="insp-h">Resumen del merge</div><div class="insp-b"><div class="mosaic">${its.slice(0, 9).map(i => `<div>${itemThumb(i)}</div>`).join("")}</div><dl class="dl"><dt>Ítems</dt><dd>${its.length}</dd><dt>Recursos</dt><dd>${its.reduce((a, b) => a + b.res, 0).toLocaleString("es")}</dd><dt>Más nuevo</dt><dd>${its.map(i => i.date).sort().at(-1) || "—"}</dd></dl><p class="muted" style="font-size:.94rem">Hacé clic en un ítem para ver de qué está hecho. <span class="kbd">Ctrl</span> + clic suma a la selección y <span class="kbd">Shift</span> + clic elige un rango.</p></div>`;
    return;
  }
  const idx = V.list.findIndex(i => i.id === it.id), cf = D.conflicts.find(c => c.items.includes(it.id));
  const types = [[it.kind === "chair" ? "OBJD" : "CASP", it.kind === "chair" ? "Definición de objeto" : "Parte de CAS (una por swatch)", it.kind === "chair" ? 1 : it.sw]];
  el.innerHTML = `<div class="insp-h">Detalle del ítem<span class="muted">${fmt(it.size)}</span></div><div class="insp-b">
   <div class="navrow"><button class="btn sm" id="iPrev" ${idx <= 0 ? "disabled" : ""} aria-label="Ítem anterior">←</button><span>${idx >= 0 ? `${idx + 1} de ${V.list.length}` : "Fuera del filtro actual"}</span><button class="btn sm" id="iNext" ${idx < 0 || idx >= V.list.length - 1 ? "disabled" : ""} aria-label="Ítem siguiente">→</button></div>
   <div class="hero" id="hero">${itemThumb(it)}</div>
   ${it.colors.length > 1 ? `<div class="swpick" role="group" aria-label="Swatches">${it.colors.map((c, i) => `<button style="background:${c}" class="${i === 0 ? "on" : ""}" data-sw="${i}" aria-label="Swatch ${i + 1}" title="Swatch ${i + 1} de ${it.sw}"></button>`).join("")}</div><div class="muted" style="font-size:.88rem">${it.sw} swatches${it.sw > it.colors.length ? `, se muestran ${it.colors.length}` : ""}</div>` : ""}
   <h3>${esc(it.short)}</h3><div class="by">de <button class="link" id="byCreator">${esc(it.creator)}</button></div>
   ${cf ? `<div class="alert"><span>Está repetido en otro archivo.</span><button class="btn sm" id="goConf">Ver</button></div>` : ""}
   ${hooks.trayNote?.(it) || ""}
   <dl class="dl"><dt>Nombre interno</dt><dd class="mono" style="font-size:.85rem;word-break:break-all;text-align:right;white-space:normal" title="${esc(it.name)}">${esc(it.name)}</dd><dt>Categoría</dt><dd>${esc(it.cat)}</dd><dt>Edad / género</dt><dd>${it.ages.length ? `${it.ages[0]} a ${it.ages.at(-1)}` : "—"} · ${it.gender}</dd><dt>Archivo modificado</dt><dd>${it.date}</dd><dt>Archivo</dt><dd class="mono" style="font-size:.85rem" title="${esc(D.merges.get(it.merge).name)}">${esc(midTrim(D.merges.get(it.merge).name, 26))}</dd></dl>
   <div class="muted" style="font-size:.88rem;margin-bottom:5px">Recursos DBPF (${it.res})</div>
   <div class="res">${types.map(([t, d, n]) => `<div><b>${t}</b><span>${n > 1 ? `${n} × ` : ""}${d}</span></div>`).join("")}<div><b>Total</b><span>${it.res} recursos${it.shared ? `, ${it.shared} compartidos con otros ítems` : ""}</span></div><div><b>TGI</b><span title="${esc(it.tgi)}">${esc(it.tgi)}</span></div></div>
   <div class="stack-v">${TAURI ? `<button class="btn primary" id="open3d">Ver en 3D</button>` : ""}<button class="btn" id="copyName">Copiar nombre interno</button><button class="btn" data-write data-real data-act="move">Mover a otro merge…</button><button class="btn" data-write data-real data-act="extract">Extraer como .package suelto</button><button class="btn danger" data-write data-real data-act="remove">Quitar del merge</button></div></div>`;
  $("#iPrev").onclick = () => stepActive(-1);
  $("#iNext").onclick = () => stepActive(1);
  $$("[data-sw]", el).forEach(b => b.onclick = () => {
    $("#hero").innerHTML = it.thumb && +b.dataset.sw === 0 ? itemThumb(it) : thumb(it.kind, it.colors[+b.dataset.sw]);
    $$("[data-sw]", el).forEach(x => x.classList.toggle("on", x === b));
  });
  $("#byCreator").onclick = () => { resetFilters(); S.f.creator = it.creator; syncFilterControls(); renderBar(); renderPills(); renderList(true); toast(`Mostrando todo lo de ${it.creator} en este merge`); };
  if (cf) $("#goConf").onclick = () => { S.conf = cf.id; hooks.go?.("conflicts"); };
  if ($("#goTray")) $("#goTray").onclick = () => { TS.open = TRUSE.get(it.id)[0]; hooks.go?.("tray"); };
  if ($("#open3d")) $("#open3d").onclick = () => it.cat === "Objetos" ? open3DObject(it) : open3D(it);
  $("#copyName").onclick = () => { navigator.clipboard?.writeText(it.name).then(() => toast("Nombre interno copiado"), () => toast("No se pudo copiar")); };
  wireInspActs(el); applyGuards(el);
}
function wireInspActs(el) { $$("[data-act]", el).forEach(b => b.onclick = () => ({ remove: openRemove, move: () => openMove(), extract: openExtract })[b.dataset.act]()); }
export function stepActive(d) {
  if (!V.list.length) return;
  let i = V.list.findIndex(x => x.id === S.active);
  i = Math.max(0, Math.min(V.list.length - 1, i < 0 ? 0 : i + d));
  S.active = V.list[i].id; S.sel = new Set([S.active]); S.anchor = S.active;
  paintSel(); renderInsp(); scrollToItem(S.active);
}

/* ------------------------------ Selección y detalles en 2da fase ------------------------------ */
export function updateSelbar() {
  const n = S.view === "explorer" && S.loc.type === "merge" ? S.sel.size : 0;
  $("#selbar").classList.toggle("show", n > 0);
  if (n) { const sz = [...S.sel].reduce((a, id) => a + (D.items.get(id)?.size || 0), 0); $("#selTxt").textContent = `${plural(n, "ítem", "ítems")} (${fmt(sz)})`; }
  applyGuards($("#selbar"));
}
export function wireSelbar() {
  $("#selRemove").onclick = () => openRemove();
  $("#selMove").onclick = () => openMove();
  $("#selExtract").onclick = () => openExtract();
  $("#selClear").onclick = () => { S.sel.clear(); paintSel(); renderInsp(); };
}
export const selectedIds = () => ([...S.sel].length ? [...S.sel] : S.active ? [S.active] : []).filter(id => inMerge(id) && D.items.get(id).merge === S.loc.id);

export function rememberView() {
  return { rel: S.loc.type === "merge" ? D.merges.get(S.loc.id)?.rel : null, path: S.loc.type === "folder" ? S.loc.path : null, open: allFolders().filter(f => f.open).map(f => f.path.join("/")) };
}
export function restoreView(v) {
  v.open.forEach(p => { const f = findFolder(p); if (f) f.open = true; });
  if (v.rel) { const m = [...D.merges.values()].find(x => x.rel === v.rel); S.loc = m ? { type: "merge", id: m.id } : { type: "folder", path: findFolder(dirOf(v.rel)) ? dirOf(v.rel) : "Mods" }; }
  else if (v.path) S.loc = { type: "folder", path: findFolder(v.path) ? v.path : "Mods" };
}
export function rememberSel() {
  const k = id => { const i = D.items.get(id); return i ? [D.merges.get(i.merge)?.rel, i.tgi] : null; };
  return { sel: [...S.sel].map(k).filter(Boolean), active: S.active ? k(S.active) : null, scroll: $("#scroll")?.scrollTop || 0 };
}
export function restoreSel(s) {
  const find = ([rel, tgi]) => { const m = [...D.merges.values()].find(x => x.rel === rel); return m ? m.items.find(id => D.items.get(id).tgi === tgi) : null; };
  S.sel = new Set(s.sel.map(find).filter(Boolean));
  S.active = s.active ? find(s.active) || null : null;
}

let detLast = 0, detTimer = null;
export const detAsked = new Set();
export function setDetLast(v) { detLast = v; }
export function detText() {
  const d = S.det; if (!d) return "empezando";
  const gb = b => (b / 1073741824).toLocaleString("es", { maximumFractionDigits: 1 });
  return `${d.done.toLocaleString("es")} de ${d.total.toLocaleString("es")} archivos, ${gb(d.doneBytes)} de ${gb(d.totalBytes)} GB`;
}
function wantDetails(rels) {
  if (!TAURI) return;
  const r = rels.filter(x => !detAsked.has(x));
  if (!r.length) return;
  r.forEach(x => detAsked.add(x));
  TAURI.core.invoke("prioritize", { rels: r }).catch(() => {});
}
async function pullDetails() {
  detTimer = null;
  if ($("#backdrop").classList.contains("show") || S.checking) { detTimer = setTimeout(pullDetails, 3000); return; }
  detLast = Date.now();
  const view = rememberView(), s = rememberSel(), ms = store.L.scanMs;
  try {
    const lib = await TAURI.core.invoke("library_now");
    lib.scanMs = ms; buildFromLibrary(lib); restoreView(view);
    if (S.loc.type === "merge" && !D.merges.has(S.loc.id)) S.loc = { type: "folder", path: "Mods" };
    S.sel.clear(); S.active = null; restoreSel(s);
    hooks.refreshChrome?.(); hooks.renderView?.(true);
    const sc = $("#scroll"); if (sc && s && s.scroll) { sc.scrollTop = s.scroll; drawVisible(); }
  } catch {}
  if (!store.L.pending && S.det) { S.det = null; toast("Listo: ya se leyeron los ítems de todos los archivos"); hooks.loadTray?.(); }
}
export function wireDetailsEvents() {
  if (!TAURI) return;
  TAURI.event.listen("details-progress", e => {
    const p = e.payload; S.det = p;
    const el = $("#detTxt"); if (el) el.textContent = detText();
    const here = S.loc.type === "folder" ? S.loc.path : S.loc.type === "merge" ? D.merges.get(S.loc.id)?.folder : null;
    if (p.finished) { clearTimeout(detTimer); pullDetails(); return; }
    if (detTimer) return;
    const wait = p.rels.some(r => dirOf(r) === here) ? 300 : Math.max(300, 20000 - (Date.now() - detLast));
    detTimer = setTimeout(pullDetails, wait);
  });
}
