/* ============================== Visita guiada ==============================
 * Oscurece la ventana menos el control que hay que usar y avanza sola cuando la persona lo usa.
 * Se abre la primera vez y se repite desde Ajustes. La parte de arriba no toca la página, para poder probarla.
 */
export const STEPS = 4;

/* number: el paso que se muestra. next: a dónde va «Saltar este paso» o «Seguir». */
export const TOUR = {
  start: { next: "library" },
  library: { number: 1, next: "off" },
  pick: { number: 1, next: "off" },
  off: { number: 2, next: "review" },
  undo: { number: 2, next: "review" },
  review: { number: 3, next: "install" },
  reviewed: { number: 3, next: "install" },
  install: { number: 4, next: "end" },
  end: { number: 4, next: null },
};

/* A qué paso se pasa según lo que ya hizo la persona. `top` es el último cambio sin deshacer. */
export function follow(step, s) {
  if (step === "library" && s.view === "explorer") return "pick";
  if (step === "pick" && s.active) return "off";
  if (step === "off" && s.top !== s.topBefore && s.top != null) return "undo";
  if (step === "undo" && s.top === s.topBefore) return "review";
  if (step === "review" && s.view === "conflicts") return "reviewed";
  if (step === "install" && s.view === "catalog") return "end";
  return step;
}

/* Sin prendas ni objetos no hay nada para abrir ni desactivar. */
export function nextStep(step, items) {
  const next = TOUR[step].next;
  return !items && (next === "library" || next === "off") ? "review" : next;
}

/* Dónde va la tarjeta: al costado, abajo o arriba de lo señalado, siempre entera en la ventana. */
export function cardPlace(hole, card, view, margin = 14) {
  if (!hole) return { x: Math.max(margin, (view.w - card.w) / 2), y: Math.max(margin, (view.h - card.h) / 2) };
  const maxX = Math.max(margin, view.w - card.w - margin), maxY = Math.max(margin, view.h - card.h - margin);
  const x = Math.min(Math.max(hole.x, margin), maxX), y = Math.min(Math.max(hole.y, margin), maxY);
  if (hole.x + hole.w + margin <= maxX) return { x: hole.x + hole.w + margin, y };
  if (hole.x - margin - card.w >= margin) return { x: hole.x - margin - card.w, y };
  if (hole.y + hole.h + margin <= maxY) return { x, y: hole.y + hole.h + margin };
  if (hole.y - margin - card.h >= margin) return { x, y: hole.y - margin - card.h };
  return { x: maxX, y: maxY };
}

/* Los cuatro rectángulos que rodean el hueco: frenan los clics afuera. */
export function around(hole, view) {
  if (!hole) return [{ x: 0, y: 0, w: view.w, h: view.h }];
  const right = hole.x + hole.w, bottom = hole.y + hole.h;
  return [
    { x: 0, y: 0, w: view.w, h: hole.y },
    { x: 0, y: bottom, w: view.w, h: view.h - bottom },
    { x: 0, y: hole.y, w: hole.x, h: hole.h },
    { x: right, y: hole.y, w: view.w - right, h: hole.h },
  ];
}

/* ------------------------------ En la página ------------------------------ */
const nav = view => `.nav[data-go="${view}"]`;
function words(step, s) {
  const closed = "Cerrá Los Sims 4 para probarlo: con el juego abierto no se cambia nada.";
  return {
    start: ["¿Es esta tu carpeta Mods?", "Te muestro en la app qué tocar para mirar tus mods, desactivar uno y deshacerlo. Podés saltar cualquier paso."],
    library: ["Mirá lo que tenés", "Tocá «Biblioteca»."],
    pick: ["Mirá lo que tenés", s.cards ? "Tocá una prenda o un objeto para ver qué es y en qué archivo está." : "Elegí una categoría o una carpeta para ver qué tiene."],
    off: ["Desactivá un archivo", s.gameOpen ? closed : "Tocá «Desactivar su archivo». El juego deja de cargarlo, pero no se borra: en el paso siguiente lo volvés a activar."],
    undo: ["Ahora deshacelo", s.gameOpen ? closed : "Tocá la flecha y tu carpeta queda como estaba. Todos los cambios quedan en el Historial."],
    review: ["Buscá repetidos", "Tocá «Revisar»."],
    reviewed: ["Buscá repetidos", "Acá aparecen los archivos que traen lo mismo. Podés quedarte con uno: los demás pasan a las copias de seguridad."],
    install: ["Instalá mods nuevos", "Tocá «Descargas»."],
    end: ["Listo", "Instalá desde acá o soltá un .zip o un .package en cualquier parte de la ventana. Esta visita queda en Ajustes."],
  }[step];
}
function targetOf(step, s) {
  return { library: nav("explorer"), pick: s.cards ? "#vwin" : "#tree", off: "#offFile", undo: "#undoBtn", review: nav("conflicts"), reviewed: "#view", install: nav("catalog"), end: "#view" }[step];
}

/* `state()` dice qué pasa en la app; `pickFolder` abre el selector y `done` anota que ya se vio. */
export function createTour({ state, pickFolder, done }) {
  let step = null, topBefore = null, drawn = "", timer = 0, root = null;

  function go(next) {
    step = next; drawn = "";
    if (!step) { clearInterval(timer); root?.remove(); root = null; done(); return; }
    if (step === "off") topBefore = state().top;
    paint();
  }
  function button(text, kind, onclick) {
    const b = document.createElement("button");
    b.type = "button"; b.className = "btn " + kind; b.textContent = text; b.onclick = onclick;
    return b;
  }
  function text(tag, cls, content) {
    const e = document.createElement(tag); e.className = cls; e.textContent = content; return e;
  }
  function card(s) {
    const box = root.querySelector(".tour-card"), [title, body] = words(step, s), def = TOUR[step];
    const head = document.createElement("div"), acts = document.createElement("div");
    head.className = "tour-head"; acts.className = "tour-acts";
    if (def.number) {
      head.append(text("span", "muted", `Paso ${def.number} de ${STEPS}`));
      if (step !== "end") head.append(button("Salir", "sm ghost", () => go(null)));
    }
    const next = () => go(nextStep(step, state().items));
    if (step === "start") acts.append(button("Empezar", "primary", next), button("Es otra carpeta…", "", pickFolder), button("Ahora no", "ghost", () => go(null)));
    else if (step === "end") acts.append(button("Listo", "primary", next));
    else if (step === "reviewed") acts.append(button("Seguir", "primary", next));
    else acts.append(button("Saltar este paso", "sm ghost", next));
    const h = text("h2", "", title); h.id = "tourTitle";
    box.replaceChildren(...(def.number ? [head] : []), h, ...(step === "start" ? [text("div", "tour-path mono", s.path)] : []), text("p", "", body), acts);
    acts.querySelector("button").focus({ preventScroll: true });
  }
  function paint() {
    let s = { ...state(), topBefore };
    const next = follow(step, s);
    if (next !== step) { step = next; if (step === "off") topBefore = s.top; s = { ...s, topBefore }; }
    // Con una ventana abierta (confirmar, elegir) la visita se corre
    root.hidden = s.modal;
    if (s.modal) return;
    const sel = targetOf(step, s), el = sel && document.querySelector(sel), view = { w: innerWidth, h: innerHeight };
    const key = [step, s.path, s.cards, s.gameOpen].join("|"), fresh = key !== drawn;
    if (fresh) { drawn = key; card(s); el?.scrollIntoView({ block: "nearest" }); }
    let hole = null;
    if (el) {
      const r = el.getBoundingClientRect(), x = Math.round(Math.max(2, r.left - 5)), y = Math.round(Math.max(2, r.top - 5));
      const w = Math.round(Math.min(view.w - 2, r.right + 5)) - x, h = Math.round(Math.min(view.h - 2, r.bottom + 5)) - y;
      if (w > 12 && h > 12) hole = { x, y, w, h };
    }
    const put = (e, r) => { e.hidden = !r || r.w <= 0 || r.h <= 0; if (!e.hidden) e.style.cssText = `left:${r.x}px;top:${r.y}px;width:${r.w}px;height:${r.h}px`; };
    const parts = around(hole, view);
    root.querySelectorAll(".tour-shade").forEach((e, i) => put(e, parts[i]));
    put(root.querySelector(".tour-ring"), hole);
    const box = root.querySelector(".tour-card"), at = cardPlace(hole, { w: box.offsetWidth, h: box.offsetHeight }, view);
    box.style.left = at.x + "px"; box.style.top = at.y + "px";
  }
  return {
    get step() { return step; },
    start() {
      if (root) return;
      root = document.createElement("div");
      root.className = "tour";
      root.innerHTML = '<i class="tour-shade"></i><i class="tour-shade"></i><i class="tour-shade"></i><i class="tour-shade"></i><i class="tour-ring"></i><section class="tour-card" role="dialog" aria-labelledby="tourTitle"></section>';
      document.body.append(root);
      timer = setInterval(paint, 150);
      go("start");
    },
  };
}
