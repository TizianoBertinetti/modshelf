/* ============================== Inicio y Conflictos ============================== */
import {
  $, $$, CAP, D, S, store, TYPE_NAMES, CT,
  fmt, esc, midTrim, plural, meterClass, baseName, dirOf, isoDate, pkgName,
  mergeSize, fileCount, folderCount, modsTotal, folderBytes, itemThumb, reveal, applyGuards, hooks,
} from "./state.js";
import { bulkGroups, conflictTitle, confirmResolveOne, confirmResolveMany } from "./ops.js";
import { openMerge, openFolder } from "./explorer.js";

// Inicio en modo simple: una sola idea por bloque y una acción clara.
function sug(id, t, d, b, write) {
  return `<section class="sug"><div><div class="t">${esc(t)}</div><div class="d">${esc(d)}</div></div><button class="btn sm" data-sug="${id}" ${write ? "data-write data-real" : ""}>${esc(b)}</button></section>`;
}
function homeSimple(att) {
  const its = [...D.items.values()], creators = new Set(its.map(i => i.creator)).size;
  let loose = 0;
  D.merges.forEach(m => { if (!m.merged) loose++; });
  D.files.forEach(f => { if (f.type === "package" && !f.error) loose++; });
  const fresh = (CT.dl || []).filter(d => !d.installed).length;
  let rootFiles = 0;
  D.merges.forEach(m => { if (!m.folder.includes("/")) rootFiles++; });
  return `<div class="simple"><div class="page-head"><h1>Tu carpeta Mods</h1><p class="sub">${its.length.toLocaleString("es")} ${its.length === 1 ? "prenda u objeto" : "prendas y objetos"} de ${creators.toLocaleString("es")} ${creators === 1 ? "creador" : "creadores"} · ${fmt(modsTotal())}</p></div>
   <section class="hs-hero ${att.length ? "warn" : "ok"}"><span class="hs-ico" aria-hidden="true"></span><div class="hs-txt"><h2>${att.length ? `Hay ${plural(att.length, "cosa para revisar", "cosas para revisar")}` : "Todo en orden"}</h2><p>${att.length ? "Nada grave: tu juego sigue funcionando, pero conviene mirarlas." : "No encontramos nada roto ni repetido en tu carpeta Mods."}</p></div><button class="btn primary" data-sug="lib">Ver mi biblioteca</button></section>
   ${att.length ? `<section class="panel todo">${att.map((a, i) => `<div class="att"><span class="dot" style="color:var(--${a.c === "red" ? "danger" : a.c})"></span><div><div class="t">${esc(a.st || a.t)}</div><div class="d">${esc(a.sd || a.d)}</div></div><button class="btn sm" data-att="${i}">${esc(a.sb || a.b)}</button></div>`).join("")}</section>` : ""}
   <h2 class="h2">Sugerencias</h2><div class="sugs">
    ${loose > 50 ? sug("merge", "Tu juego puede cargar más rápido", `Tenés ${loose.toLocaleString("es")} archivos sueltos. Juntarlos en pocos archivos grandes acelera la pantalla de carga.`, "Juntar archivos…", true) : ""}
    ${rootFiles > 30 ? sug("order", "Tu carpeta está desordenada", `${rootFiles.toLocaleString("es")} archivos están sueltos en Mods, sin carpeta. Te proponemos un orden por tipo, con vista previa.`, "Ver orden sugerido…", true) : ""}
    ${fresh ? sug("dl", "Tenés descargas nuevas", `${plural(fresh, "archivo bajado", "archivos bajados")} en los últimos días que todavía no instalaste.`, "Ver descargas") : ""}
    ${sug("install", "Instalar un mod nuevo", "Soltá un .zip o un .package en cualquier parte de la ventana, o elegilo desde acá.", "Instalar…")}
   </div></div>`;
}

export function renderHome() {
  const L = store.L;
  const merges = [...D.merges.values()], over = merges.filter(m => m.size > CAP).sort((a, b) => b.size - a.size);
  const broken = L.packages.map((p, i) => ({ p, i })).filter(x => x.p.error), deep = L.scripts.filter(s => s.depth > L.scriptMaxDepth);
  const dupCas = D.conflicts.filter(c => c.items.length);
  const att = [];
  if (broken.length) att.push({ t: plural(broken.length, "archivo dañado", "archivos dañados"), d: broken.slice(0, 2).map(x => baseName(x.p.rel)).join(", ") + (broken.length > 2 ? "…" : "") + ". El juego puede ignorarlos o fallar al cargarlos.", b: "Ver", fn: () => openFolder(dirOf(broken[0].p.rel)), c: "red", st: plural(broken.length, "archivo dañado", "archivos dañados"), sd: "El juego no los puede usar. Podés sacarlos de la carpeta sin perder nada más." });
  if (deep.length) att.push({ t: plural(deep.length, "script demasiado profundo", "scripts demasiado profundos"), d: `El juego solo carga .ts4script hasta ${L.scriptMaxDepth} carpeta dentro de Mods. ${baseName(deep[0].rel)}`, b: "Ver", fn: () => openFolder(dirOf(deep[0].rel)), c: "red", st: plural(deep.length, "mod de juego que el juego no encuentra", "mods de juego que el juego no encuentra"), sd: "Están en demasiadas subcarpetas. Hay que subirlos a una carpeta de profundidad como máximo." });
  if (dupCas.length) att.push({ t: plural(dupCas.reduce((a, c) => a + c.items.length, 0), "ítem repetido entre archivos", "ítems repetidos entre archivos"), d: "El mismo CC está en más de un archivo y el juego usa una sola copia.", b: "Revisar", fn: () => hooks.go?.("conflicts"), c: "amber", st: plural(dupCas.reduce((a, c) => a + c.items.length, 0), "prenda u objeto repetido", "prendas u objetos repetidos"), sd: "Tenés dos copias de lo mismo en archivos distintos. Quedarte con una libera espacio." });
  if (over.length) att.push({ t: plural(over.length, "archivo supera 500 MB", "archivos superan 500 MB"), d: `El más grande es ${over[0].name} (${fmt(over[0].size)}).`, b: "Abrir", fn: () => openMerge(over[0].id), c: "amber", st: plural(over.length, "archivo muy grande", "archivos muy grandes"), sd: "Los archivos de más de 500 MB pueden hacer que el juego cargue lento.", sb: "Ver" });
  const top = [...merges].sort((a, b) => b.size - a.size).slice(0, 6);
  const tops = D.root.children.filter(c => c.type === "folder").map(f => ({ name: f.name, path: f.path.join("/"), size: folderBytes(f) })).filter(f => f.size > 0).sort((a, b) => b.size - a.size);
  const maxF = tops[0]?.size || 1, nItems = D.items.size, withThumb = [...D.items.values()].filter(i => i.thumb).length;
  const cats = {}; D.items.forEach(i => cats[i.cat] = (cats[i.cat] || 0) + 1);
  const topCats = Object.entries(cats).sort((a, b) => b[1] - a[1]).slice(0, 8), maxC = topCats[0]?.[1] || 1;
  $("#view").innerHTML = `<div class="page">${homeSimple(att)}<div class="adv">
   <div style="display:flex;justify-content:space-between;align-items:flex-end;gap:12px;flex-wrap:wrap"><div><h1>Inicio</h1><div class="sub mono">${esc(L.modsPath)}</div></div>
    <div style="display:flex;gap:8px"><button class="btn" id="hRescan">Volver a escanear</button><button class="btn primary" id="hExplore">Explorar</button></div></div>
   <div class="kpis">
    <div class="kpi"><div class="l">Espacio en Mods</div><div class="v">${(modsTotal() / 1073741824).toFixed(1).replace(".", ",")} <small>GB</small></div><div class="f"><span>${fileCount().toLocaleString("es")} archivos</span><span>${folderCount()} carpetas</span></div></div>
    <div class="kpi"><div class="l">Ítems de CC</div><div class="v">${nItems.toLocaleString("es")}</div><div class="f"><span>${L.items.reduce((a, i) => a + i.sw, 0).toLocaleString("es")} swatches</span><span>${Math.round(withThumb / Math.max(1, nItems) * 100)} % con miniatura</span></div></div>
    <div class="kpi"><div class="l">Claves repetidas</div><div class="v" style="color:${D.conflicts.length ? "var(--danger)" : "inherit"}">${D.conflicts.length}</div><div class="f"><span>grupos de archivos</span><button class="link" data-goto="conflicts">Ver</button></div></div>
    <div class="kpi"><div class="l">Archivos con ítems</div><div class="v">${D.merges.size.toLocaleString("es")}</div><div class="f"><span>${merges.filter(m => m.merged).length} merges</span><span>${over.length ? plural(over.length, "supera", "superan") + " 500 MB" : "todos bajo 500 MB"}</span></div></div>
   </div>
   <div class="cols">
    <div style="display:grid;gap:12px;align-content:start">
     <section class="panel"><div class="panel-h">Archivos más grandes<button class="link" data-goto="explorer">Explorar</button></div>
      ${top.map(m => `<div class="prow"><span class="nm" title="${esc(m.rel)}">${esc(m.name)}</span><div class="meter"><i class="${meterClass(m.size)}" style="width:${Math.min(100, m.size / CAP * 100)}%"></i></div><span class="mono muted" style="text-align:right">${fmt(m.size)}</span><button class="btn sm" data-open="${m.id}">Abrir</button></div>`).join("")}</section>
     <section class="panel"><div class="panel-h">Distribución por carpeta</div>
      ${tops.map(f => `<div class="prow" style="grid-template-columns:minmax(0,1fr) 140px 72px"><button class="link" style="color:var(--text-primary);text-align:left;font-weight:550" data-folder-open="${esc(f.path)}">${esc(f.name)}</button><div class="meter"><i style="width:${f.size / maxF * 100}%;background:var(--blue)"></i></div><span class="mono muted" style="text-align:right">${fmt(f.size)}</span></div>`).join("")}</section>
    </div>
    <div style="display:grid;gap:12px;align-content:start">
     <section class="panel"><div class="panel-h">Atención recomendada${att.length ? `<span class="tag amber">${plural(att.length, "aviso", "avisos")}</span>` : ""}</div>
      ${att.length ? att.map((a, i) => `<div class="att"><span class="dot" style="color:var(--${a.c === "red" ? "danger" : a.c})"></span><div><div class="t">${esc(a.t)}</div><div class="d">${esc(a.d)}</div></div><button class="btn sm" data-att="${i}">${a.b}</button></div>`).join("") : `<div class="empty" style="padding:40px"><h3>Todo en orden</h3><p>No hay nada que requiera tu atención.</p></div>`}</section>
     <section class="panel"><div class="panel-h">Ítems por categoría</div>
      ${topCats.map(([c, n]) => `<div class="prow" style="grid-template-columns:minmax(0,1fr) 140px 72px"><span>${esc(c)}</span><div class="meter"><i style="width:${n / maxC * 100}%;background:var(--purple)"></i></div><span class="mono muted" style="text-align:right">${n.toLocaleString("es")}</span></div>`).join("")}
      <div class="muted" style="padding:10px 14px;font-size:.9rem">Último escaneo: ${(L.scanMs / 1000).toFixed(1).replace(".", ",")} s, ${L.reindexed ? plural(L.reindexed, "archivo leído", "archivos leídos") + " de nuevo" : "todo desde la caché"}.${L.hdd === true ? " Mods está en un disco mecánico: leer todo desde cero va a unos 100 MB por segundo, así que la primera vez (o si se borra la caché) puede tardar bastantes minutos." : L.hdd === false ? " Mods está en un disco sólido." : ""}</div></section>
    </div>
   </div></div></div>`;
  $$("[data-sug]").forEach(b => b.onclick = () => ({ lib: () => hooks.go?.("explorer"), merge: () => hooks.openWizard?.(), order: () => hooks.openOrganize?.(), dl: () => hooks.go?.("catalog"), install: () => hooks.go?.("install") })[b.dataset.sug]());
  applyGuards($("#view"));
  $("#hExplore").onclick = () => hooks.go?.("explorer");
  $("#hRescan").onclick = () => hooks.boot?.(true);
  $$("[data-goto]").forEach(b => b.onclick = () => hooks.go?.(b.dataset.goto));
  $$("[data-open]").forEach(b => b.onclick = () => openMerge(b.dataset.open));
  $$("[data-att]").forEach(b => b.onclick = () => att[+b.dataset.att].fn());
  $$("[data-folder-open]").forEach(b => b.onclick = () => { S.view = "explorer"; S.loc = { type: "folder", path: b.dataset.folderOpen }; hooks.renderView?.(true); hooks.refreshChrome?.(); });
}

export function renderConflicts(focusId) {
  const L = store.L, list = [...D.conflicts].sort((a, b) => b.items.length - a.items.length || b.keys - a.keys);
  if (!list.find(c => c.id === S.conf)) S.conf = list[0]?.id;
  const c = list.find(x => x.id === S.conf);
  $("#view").innerHTML = `<div class="cf-layout"><aside class="cf-list" aria-label="Lista de conflictos"><div style="padding:14px"><h1 style="font-size:1.38rem"><span class="simple">Repetidos</span><span class="adv">Claves repetidas</span></h1><p class="sub">${list.length ? plural(list.length, "grupo de archivos", "grupos de archivos") : "Ninguna"}</p>${bulkGroups(list).length > 1 ? `<button class="btn sm" data-write data-real id="cfAllCC" style="margin-top:10px" title="Solo grupos donde todos los archivos son merges (Merged_…)"><span class="simple">Quedarme con lo más nuevo en ${bulkGroups(list).length} grupos</span><span class="adv">Conservar el más nuevo en los ${bulkGroups(list).length} entre merges</span></button>` : ""}</div>
   ${list.map(x => `<button class="cf-item ${x.id === S.conf ? "on" : ""}" data-cf="${x.id}" aria-current="${x.id === S.conf}"><div style="display:flex;justify-content:space-between;gap:6px"><span class="t">${esc(conflictTitle(x))}</span>${x.items.length ? '<span class="tag amber">CC</span>' : ""}</div><div class="d">${x.packages.slice(0, 2).map(p => esc(midTrim(pkgName(p), 24))).join(" y ")}${x.packages.length > 2 ? ` y ${x.packages.length - 2} más` : ""}</div></button>`).join("")}</aside>
   <section class="page" id="cfDetail"></section></div>`;
  $$("[data-cf]").forEach(b => b.onclick = () => { S.conf = b.dataset.cf; renderConflicts(b.dataset.cf); applyGuards($("#view")); });
  if ($("#cfAllCC")) $("#cfAllCC").onclick = () => confirmResolveMany(bulkGroups(list));
  if (focusId) $(`[data-cf="${focusId}"]`)?.focus();
  const d = $("#cfDetail");
  if (!c) { d.innerHTML = '<div class="empty"><h3>No hay nada repetido</h3><p>Cada prenda, objeto y mod está una sola vez en tu carpeta Mods.</p></div>'; return; }
  const newest = Math.max(...c.packages.map(p => L.packages[p].modified));
  const types = Object.entries(c.types).sort((a, b) => b[1] - a[1]);
  const its = c.items.map(id => D.items.get(id)).filter(Boolean), shown = its.slice(0, 60);
  d.innerHTML = `<h1 style="font-size:1.45rem">${esc(conflictTitle(c))}</h1><div class="sub adv">${types.map(([t, n]) => `${n.toLocaleString("es")} ${esc(TYPE_NAMES[t] || t)}`).join(", ")}</div><p class="sub simple">${c.items.length ? "Tenés la misma prenda u objeto en más de un archivo. El juego muestra una sola copia." : "Estos archivos traen lo mismo. Suele pasar con dos versiones de un mismo mod."}</p>
   <div class="rec simple"><button class="btn primary" data-write data-real id="cfNewest">Quedarme con el más nuevo</button><span class="muted">Los demás se guardan en las copias de seguridad.</span></div>
   <div class="cf-files">${c.packages.map(p => { const P = L.packages[p], m = D.merges.get("m" + p); return `<div class="cf-file"><div style="min-width:0"><div class="nm" title="${esc(P.rel)}">${esc(baseName(P.rel))}</div><div class="p" title="${esc(P.rel)}">${esc(dirOf(P.rel))} · ${fmt(P.size)} · ${isoDate(P.modified)}</div></div>${P.modified === newest && c.packages.length > 1 ? '<span class="tag green">El más nuevo</span>' : "<span></span>"}<div style="display:flex;gap:6px">${m ? `<button class="btn sm" data-om="${m.id}">Abrir</button>` : ""}<button class="btn sm adv" data-rv="${esc(P.rel)}">Mostrar</button><button class="btn sm ${P.modified === newest ? "primary" : ""}" data-write data-real data-keep="${p}"><span class="simple">Quedarme con este</span><span class="adv">Conservar este</span></button></div></div>`; }).join("")}</div>
   ${its.length ? `<div class="panel-h" style="padding:0">Ítems afectados (${its.length})</div><div class="cf-items">${shown.map(i => `<button data-it="${i.id}" title="${esc(i.name)}"><div class="th">${itemThumb(i)}</div><span>${esc(i.short)}</span><span class="muted">${esc(midTrim(D.merges.get(i.merge).name, 18))}</span></button>`).join("")}</div>${its.length > shown.length ? `<p class="muted" style="font-size:.9rem">Y ${its.length - shown.length} más.</p>` : ""}` : ""}
   <details class="adv" style="margin-top:14px"><summary class="muted" style="cursor:pointer;font-size:.94rem">Claves de ejemplo</summary><div class="mono" style="font-size:.88rem;line-height:1.7;margin-top:6px">${c.sample.map(esc).join("<br>")}</div></details>
   <div class="explain">${c.items.length ? "El mismo CC está en más de un archivo. El juego carga una sola copia y la otra solo ocupa lugar; si las versiones son distintas, no sabés cuál vas a ver." : "Estos archivos definen los mismos recursos. Suele pasar con dos versiones de un mismo mod o con packs que incluyen lo mismo."} Al conservar uno, los demás archivos pierden estas claves${c.items.length ? " y las mallas y texturas que solo usaban esos ítems" : ""}. Los originales quedan en <span class="mono">Modshelf_Backups</span> y podés deshacerlo con Ctrl+Z.${c.packages.every(p => /^merged/i.test(pkgName(p))) ? "" : " <b>Ojo:</b> si uno de estos mods pisa al otro a propósito (un parche, un reemplazo por defecto, una traducción), conservá el que tiene que ganar."}</div>`;
  $$("[data-om]", d).forEach(b => b.onclick = () => openMerge(b.dataset.om));
  $$("[data-rv]", d).forEach(b => b.onclick = () => reveal(b.dataset.rv));
  $$("[data-it]", d).forEach(b => b.onclick = () => { const it = D.items.get(b.dataset.it); openMerge(it.merge, it.id); });
  $$("[data-keep]", d).forEach(b => b.onclick = () => confirmResolveOne(c, +b.dataset.keep));
  const nw = $("#cfNewest", d);
  if (nw) nw.onclick = () => confirmResolveOne(c, c.packages.find(p => L.packages[p].modified === newest));
  applyGuards(d);
}
