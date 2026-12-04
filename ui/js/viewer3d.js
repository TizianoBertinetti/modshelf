/* ============================== Visor 3D (WebGL) ============================== */
import { $, $$, TAURI, C3, D, store, esc, plural, thumbUrl } from "./state.js";
import { openModal } from "./modals.js";

function m4mul(a, b) {
  const o = new Float32Array(16);
  for (let i = 0; i < 4; i++) for (let j = 0; j < 4; j++) {
    let s = 0; for (let k = 0; k < 4; k++) s += a[k * 4 + j] * b[i * 4 + k];
    o[i * 4 + j] = s;
  }
  return o;
}
function m4persp(fov, asp, n, f) {
  const t = 1 / Math.tan(fov / 2), o = new Float32Array(16);
  o[0] = t / asp; o[5] = t; o[10] = (f + n) / (n - f); o[11] = -1; o[14] = 2 * f * n / (n - f);
  return o;
}
const dot3 = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross3 = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const norm3 = a => { const l = Math.hypot(...a) || 1; return a.map(x => x / l); };
function m4look(e, c) {
  const z = norm3([e[0] - c[0], e[1] - c[1], e[2] - c[2]]), x = norm3(cross3([0, 1, 0], z)), y = cross3(z, x);
  return new Float32Array([x[0], y[0], z[0], 0, x[1], y[1], z[1], 0, x[2], y[2], z[2], 0, -dot3(x, e), -dot3(y, e), -dot3(z, e), 1]);
}
function parseMeshes(buf) {
  const dv = new DataView(buf);
  if (new TextDecoder().decode(new Uint8Array(buf, 0, 4)) !== "SVM1") throw new Error("Respuesta inválida");
  let o = 4; const n = dv.getUint32(o, true); o += 4; const out = [];
  for (let k = 0; k < n; k++) {
    const nv = dv.getUint32(o, true), ni = dv.getUint32(o + 4, true); o += 8;
    const f = cnt => { const a = new Float32Array(buf.slice(o, o + cnt * 4)); o += cnt * 4; return a; };
    const pos = f(nv * 3), nrm = f(nv * 3), uv = f(nv * 2), idx = new Uint32Array(buf.slice(o, o + ni * 4)); o += ni * 4;
    out.push({ pos, nrm, uv, idx });
  }
  return out;
}
function makeViewer(canvas) {
  const gl = canvas.getContext("webgl2", { antialias: true, alpha: true, premultipliedAlpha: false });
  if (!gl) return null;
  const sh = (t, src) => {
    const s = gl.createShader(t); gl.shaderSource(s, src); gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s));
    return s;
  };
  const prog = gl.createProgram();
  gl.attachShader(prog, sh(gl.VERTEX_SHADER, `#version 300 es
in vec3 aP;in vec3 aN;in vec2 aT;uniform mat4 uMVP;out vec3 vN;out vec2 vT;out vec3 vP;
void main(){gl_Position=uMVP*vec4(aP,1.);vN=aN;vT=aT;vP=aP;}`));
  gl.attachShader(prog, sh(gl.FRAGMENT_SHADER, `#version 300 es
precision mediump float;in vec3 vN;in vec2 vT;in vec3 vP;uniform sampler2D uTex;uniform bool uHasTex;uniform vec3 uEye;uniform vec3 uColor;uniform bool uOnSkin;uniform sampler2D uSkin;uniform bool uHasSkin;uniform bool uIsSkin;uniform bool uBlend;out vec4 o;
void main(){vec3 skin=uHasSkin?texture(uSkin,vT).rgb:uColor;vec4 c=uHasTex?texture(uTex,vT):vec4(uIsSkin?skin:uColor,1.);
 if(uOnSkin&&uHasTex)c=vec4(mix(skin,c.rgb,c.a),1.);else if(uBlend){if(c.a<.02)discard;}else if(c.a<.4)discard;
 vec3 n=normalize(vN);if(!gl_FrontFacing)n=-n;vec3 v=normalize(uEye-vP);
 float key=max(dot(n,normalize(vec3(.5,.8,.7))),0.),fill=max(dot(n,normalize(vec3(-.6,.3,-.4))),0.);
 float rim=pow(1.-max(dot(n,v),0.),3.);
 o=vec4(c.rgb*(.42+.62*key+.18*fill)+rim*.12,uBlend?max(c.a,.12):1.);}`));
  gl.linkProgram(prog); gl.useProgram(prog);
  const loc = {
    p: gl.getAttribLocation(prog, "aP"), n: gl.getAttribLocation(prog, "aN"), t: gl.getAttribLocation(prog, "aT"),
    mvp: gl.getUniformLocation(prog, "uMVP"), has: gl.getUniformLocation(prog, "uHasTex"),
    eye: gl.getUniformLocation(prog, "uEye"), color: gl.getUniformLocation(prog, "uColor"),
    onSkin: gl.getUniformLocation(prog, "uOnSkin"), skin: gl.getUniformLocation(prog, "uSkin"),
    hasSkin: gl.getUniformLocation(prog, "uHasSkin"), isSkin: gl.getUniformLocation(prog, "uIsSkin"),
    blend: gl.getUniformLocation(prog, "uBlend"),
  };
  gl.uniform1i(gl.getUniformLocation(prog, "uTex"), 0); gl.uniform1i(loc.skin, 1);
  const st = { meshes: [], base: [], parts: [], showBase: true, tex: null, skin: null, onSkin: false, yaw: 0.5, pitch: 0.1, dist: 3, center: [0, 1, 0], radius: 1, raf: 0 };
  const draw = () => {
    st.raf = 0;
    const w = canvas.clientWidth, h = canvas.clientHeight, dpr = devicePixelRatio || 1;
    if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) { canvas.width = Math.round(w * dpr); canvas.height = Math.round(h * dpr); }
    gl.viewport(0, 0, canvas.width, canvas.height); gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.enable(gl.DEPTH_TEST); gl.disable(gl.CULL_FACE);
    const c = st.center, eye = [c[0] + st.dist * Math.cos(st.pitch) * Math.sin(st.yaw), c[1] + st.dist * Math.sin(st.pitch), c[2] + st.dist * Math.cos(st.pitch) * Math.cos(st.yaw)];
    gl.uniformMatrix4fv(loc.mvp, false, m4mul(m4persp(0.6, w / Math.max(h, 1), st.radius * 0.02, st.radius * 40), m4look(eye, c)));
    gl.uniform3fv(loc.eye, eye);
    if (st.showBase) { gl.uniform1i(loc.has, 0); gl.uniform3f(loc.color, 0.80, 0.65, 0.56); for (const m of st.base) { gl.bindVertexArray(m.vao); gl.drawElements(gl.TRIANGLES, m.count, gl.UNSIGNED_INT, 0); } }
    const onSkin = st.onSkin && !!st.tex;
    gl.uniform1i(loc.onSkin, onSkin ? 1 : 0);
    if (onSkin) gl.uniform3f(loc.color, 0.80, 0.65, 0.56); else gl.uniform3f(loc.color, 0.72, 0.74, 0.78);
    gl.uniform1i(loc.has, st.tex ? 1 : 0);
    if (st.tex) { gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, st.tex); }
    for (const m of st.meshes) { gl.bindVertexArray(m.vao); gl.drawElements(gl.TRIANGLES, m.count, gl.UNSIGNED_INT, 0); }
    gl.uniform1i(loc.onSkin, 0);
    gl.uniform1i(loc.hasSkin, st.skin ? 1 : 0);
    if (st.skin) { gl.activeTexture(gl.TEXTURE1); gl.bindTexture(gl.TEXTURE_2D, st.skin); gl.activeTexture(gl.TEXTURE0); }
    const order = [...st.parts.filter(p => !p.blend), ...st.parts.filter(p => p.blend)];
    for (const p of order) {
      gl.uniform1i(loc.onSkin, p.onSkin ? 1 : 0); gl.uniform1i(loc.isSkin, p.skin ? 1 : 0); gl.uniform1i(loc.blend, p.blend ? 1 : 0);
      if (p.blend) { gl.enable(gl.BLEND); gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA); gl.depthMask(false); }
      else { gl.disable(gl.BLEND); gl.depthMask(true); }
      if (p.skin || !p.tex) { gl.uniform1i(loc.has, 0); gl.uniform3f(loc.color, ...(p.skin || p.onSkin ? [0.80, 0.65, 0.56] : [0.72, 0.74, 0.78])); }
      else { gl.uniform1i(loc.has, 1); gl.uniform3f(loc.color, 0.80, 0.65, 0.56); gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, p.tex); }
      for (const m of p.arr) { gl.bindVertexArray(m.vao); gl.drawElements(gl.TRIANGLES, m.count, gl.UNSIGNED_INT, 0); }
    }
    gl.disable(gl.BLEND); gl.depthMask(true); gl.uniform1i(loc.blend, 0); gl.uniform1i(loc.onSkin, 0); gl.uniform1i(loc.isSkin, 0); gl.uniform1i(loc.hasSkin, 0);
  };
  const req = () => { if (!st.raf) st.raf = requestAnimationFrame(draw); };
  const buf = (data, attr, size) => { const b = gl.createBuffer(); gl.bindBuffer(gl.ARRAY_BUFFER, b); gl.bufferData(gl.ARRAY_BUFFER, data, gl.STATIC_DRAW); gl.enableVertexAttribArray(attr); gl.vertexAttribPointer(attr, size, gl.FLOAT, false, 0, 0); return b; };
  const mk = list => list.map(m => {
    const vao = gl.createVertexArray(); gl.bindVertexArray(vao);
    const bufs = [buf(m.pos, loc.p, 3), buf(m.nrm, loc.n, 3), buf(m.uv, loc.t, 2)];
    const ib = gl.createBuffer(); gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, ib); gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, m.idx, gl.STATIC_DRAW);
    bufs.push(ib); gl.bindVertexArray(null);
    const lo = [1e9, 1e9, 1e9], hi = [-1e9, -1e9, -1e9];
    for (let i = 0; i < m.pos.length; i += 3) for (let k = 0; k < 3; k++) { lo[k] = Math.min(lo[k], m.pos[i + k]); hi[k] = Math.max(hi[k], m.pos[i + k]); }
    return { vao, bufs, count: m.idx.length, lo, hi };
  });
  const free = arr => arr.forEach(m => { gl.deleteVertexArray(m.vao); m.bufs.forEach(b => gl.deleteBuffer(b)); });
  const frame = () => {
    const all = [...st.meshes, ...(st.showBase ? st.base : []), ...st.parts.flatMap(p => p.arr)];
    if (!all.length) return;
    const lo = [0, 1, 2].map(k => Math.min(...all.map(m => m.lo[k]))), hi = [0, 1, 2].map(k => Math.max(...all.map(m => m.hi[k])));
    st.center = [0, 1, 2].map(k => (lo[k] + hi[k]) / 2);
    st.radius = Math.max(0.05, Math.hypot(hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]) / 2);
    api.reset();
  };
  const api = {
    setMeshes(list, onSkin) { free(st.meshes); st.meshes = mk(list); st.onSkin = !!onSkin; frame(); return { verts: list.reduce((a, m) => a + m.pos.length / 3, 0), tris: list.reduce((a, m) => a + m.idx.length / 3, 0) }; },
    setBase(list) { free(st.base); st.base = mk(list); frame(); },
    clearParts() { st.parts.forEach(p => { free(p.arr); if (p.tex) gl.deleteTexture(p.tex); }); st.parts = []; req(); },
    addPart(list, img, skin, onSkin, blend) {
      const p = { arr: mk(list), tex: null, skin, onSkin, blend: !!blend };
      if (img && !skin) {
        p.tex = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, p.tex); gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, img);
        gl.generateMipmap(gl.TEXTURE_2D); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      }
      st.parts.push(p); req();
      return p.arr.reduce((a, m) => a + m.count / 3, 0);
    },
    setSkin(img) {
      if (st.skin) gl.deleteTexture(st.skin); st.skin = null;
      if (img) {
        st.skin = gl.createTexture(); gl.activeTexture(gl.TEXTURE1); gl.bindTexture(gl.TEXTURE_2D, st.skin);
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, img); gl.generateMipmap(gl.TEXTURE_2D);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
        gl.activeTexture(gl.TEXTURE0);
      }
      req();
    },
    fit() { frame(); },
    showBase(on) { st.showBase = on; frame(); },
    setTexture(img) {
      if (st.tex) { gl.deleteTexture(st.tex); st.tex = null; }
      if (img) {
        st.tex = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, st.tex);
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, img); gl.generateMipmap(gl.TEXTURE_2D);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
        gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      }
      req();
    },
    reset() { st.yaw = 0.5; st.pitch = 0.1; st.dist = st.radius / Math.tan(0.3) * 1.08; req(); },
    dispose() { st.meshes = []; const l = gl.getExtension("WEBGL_lose_context"); if (l) l.loseContext(); },
  };
  let drag = null;
  canvas.onpointerdown = e => { drag = { x: e.clientX, y: e.clientY }; canvas.setPointerCapture(e.pointerId); };
  canvas.onpointermove = e => { if (!drag) return; st.yaw -= (e.clientX - drag.x) * 0.01; st.pitch = Math.max(-1.4, Math.min(1.4, st.pitch + (e.clientY - drag.y) * 0.01)); drag = { x: e.clientX, y: e.clientY }; req(); };
  canvas.onpointerup = () => drag = null;
  canvas.onwheel = e => { e.preventDefault(); st.dist = Math.max(st.radius * 0.4, Math.min(st.radius * 10, st.dist * (e.deltaY > 0 ? 1.12 : 0.89))); req(); };
  canvas.ondblclick = () => api.reset();
  canvas.tabIndex = 0;
  canvas.onkeydown = e => { const k = { ArrowLeft: [0.15, 0], ArrowRight: [-0.15, 0], ArrowUp: [0, 0.1], ArrowDown: [0, -0.1] }[e.key]; if (k) { e.preventDefault(); st.yaw += k[0]; st.pitch = Math.max(-1.4, Math.min(1.4, st.pitch + k[1])); req(); } };
  new ResizeObserver(req).observe(canvas);
  return api;
}
async function c3get(path, kind) {
  const r = await fetch(C3 + path, { cache: "no-store" });
  if (!r.ok) throw new Error(await r.text());
  return kind === "json" ? r.json() : r.arrayBuffer();
}
function c3image(path) {
  return new Promise((ok, bad) => {
    const im = new Image(); im.crossOrigin = "anonymous";
    im.onload = () => ok(im);
    im.onerror = () => fetch(C3 + path).then(r => r.text()).then(t => bad(new Error(t || "Sin textura"))).catch(() => bad(new Error("Sin textura")));
    im.src = C3 + path;
  });
}
function isTranslucent(img) {
  try {
    const c = document.createElement("canvas"), w = c.width = 64, h = c.height = 64, g = c.getContext("2d", { willReadFrequently: true });
    g.drawImage(img, 0, 0, w, h);
    const d = g.getImageData(0, 0, w, h).data; let mid = 0, seen = 0;
    for (let i = 3; i < d.length; i += 4) { if (d[i] > 8) { seen++; if (d[i] < 215) mid++; } }
    return seen > 0 && mid / seen > 0.25;
  } catch { return false; }
}

let V3 = null;
export async function open3D(it) {
  const m = D.merges.get(it.merge), key = it.tgi.split(":").join("/");
  openModal(`<div class="modal-h"><h2>${esc(it.short)}</h2><p>${esc(it.cat)}, ${esc(m.name)}</p></div>
   <div class="modal-b"><div class="v3wrap" id="v3wrap"><canvas id="v3c" aria-label="Vista 3D de ${esc(it.short)}. Flechas para girar."></canvas><div class="v3msg" id="v3msg">Cargando la malla…</div><div class="v3hint">Arrastrá para girar, rueda para acercar, doble clic para centrar.</div></div>
   <div class="swpick" id="v3sw" role="group" aria-label="Swatches" style="margin-top:10px"></div></div>
   <div class="modal-f"><span class="muted" id="v3info" style="font-size:.9rem"></span><div class="r"><button class="btn" id="v3body" aria-pressed="true">Ocultar cuerpo</button><button class="btn" id="v3bg">Fondo claro</button><button class="btn" data-close>Cerrar</button></div></div>`, { wide: true, kind: "v3" });
  const msg = t => { const el = $("#v3msg"); if (el) { el.textContent = t || ""; el.style.display = t ? "grid" : "none"; } };
  V3?.dispose(); V3 = makeViewer($("#v3c"));
  if (!V3) { msg("Esta computadora no puede mostrar 3D (WebGL 2 no está disponible)."); return; }
  $("#v3bg").onclick = () => { const w = $("#v3wrap"); w.classList.toggle("light"); $("#v3bg").textContent = w.classList.contains("light") ? "Fondo oscuro" : "Fondo claro"; };
  let sw = [], info = {};
  try { info = await c3get(`/swatches/${it.p}/${key}`, "json"); sw = info.swatches; } catch { sw = [{ key }]; }
  const ag = info.ageGender || 0, set = ag & 0x78 ? (ag & 0x1000 && !(ag & 0x2000) ? "ym" : "yf") : ag & 0x04 ? "cu" : ag & 0x02 ? "pu" : ag & 0x80 ? "iu" : null;
  const skip = { 3: ["head"], 5: ["top", "bottom"], 6: ["top"], 7: ["bottom"], 8: ["shoes"] }[info.bodyType] || [];
  const bodyBtn = $("#v3body");
  if (!set) { bodyBtn.disabled = true; bodyBtn.title = "No hay cuerpo base para esta edad"; }
  else Promise.all(["head", "top", "bottom", "shoes"].filter(s => !skip.includes(s)).map(s => c3get(`/base/${set}/${s}`).then(parseMeshes).catch(() => []))).then(parts => {
    const list = parts.flat(); if (!V3) return;
    if (!list.length) { bodyBtn.disabled = true; bodyBtn.title = "No se encontró el juego instalado"; return; }
    V3.setBase(list);
  });
  bodyBtn.onclick = () => { const on = bodyBtn.getAttribute("aria-pressed") !== "true"; bodyBtn.setAttribute("aria-pressed", on); bodyBtn.textContent = on ? "Ocultar cuerpo" : "Mostrar cuerpo"; V3?.showBase(on); };
  const meshCache = new Map(); let token = 0;
  const show = async i => {
    const my = ++token, k = sw[i].key;
    $$("#v3sw button").forEach((b, j) => b.classList.toggle("on", j === i));
    msg("Cargando la malla…");
    try {
      let ms = meshCache.get(k);
      if (!ms) { ms = parseMeshes(await c3get(`/mesh/${it.p}/${k}`)); meshCache.set(k, ms); }
      if (my !== token || !V3) return;
      const s = V3.setMeshes(ms, [5, 6, 7, 8].includes(info.bodyType)); msg("");
      $("#v3info").textContent = `${s.verts.toLocaleString("es")} vértices, ${s.tris.toLocaleString("es")} triángulos${sw.length > 1 ? `, swatch ${i + 1} de ${sw.length}` : ""}`;
      try { const img = await c3image(`/tex/${it.p}/${k}`); if (my === token && V3) V3.setTexture(img); }
      catch (e) { if (my === token && V3) { V3.setTexture(null); $("#v3info").textContent += `. ${e.message}`; } }
    } catch (e) { if (my === token) msg(e.message); }
  };
  $("#v3sw").innerHTML = sw.length > 1 ? sw.map((s, i) => `<button style="background:${s.color || "#64748B"}" aria-label="Swatch ${i + 1}" title="Swatch ${i + 1} de ${sw.length}"></button>`).join("") : "";
  $$("#v3sw button").forEach((b, i) => b.onclick = () => show(i));
  show(Math.max(0, sw.findIndex(s => s.key === key)));
}
export async function open3DObject(it) {
  const m = D.merges.get(it.merge);
  openModal(`<div class="modal-h"><h2>${esc(it.short)}</h2><p>${esc(it.cat)}, ${esc(m.name)}</p></div>
   <div class="modal-b"><div class="v3wrap" id="v3wrap"><canvas id="v3c" aria-label="Vista 3D de ${esc(it.short)}. Flechas para girar."></canvas><div class="v3msg" id="v3msg">Cargando el modelo…</div><div class="v3hint">Arrastrá para girar, rueda para acercar, doble clic para centrar.</div></div>
   <div id="v3st" role="group" aria-label="Estado del objeto" style="margin-top:8px;display:flex;gap:6px;flex-wrap:wrap;align-items:center"></div><div class="swpick obj" id="v3sw" role="group" aria-label="Colores"></div></div>
   <div class="modal-f"><span class="muted" id="v3info" style="font-size:.9rem"></span><div class="r"><button class="btn" id="v3bg">Fondo claro</button><button class="btn" data-close>Cerrar</button></div></div>`, { wide: true, kind: "v3" });
  const msg = t => { const el = $("#v3msg"); if (el) { el.textContent = t || ""; el.style.display = t ? "grid" : "none"; } };
  V3?.dispose(); V3 = makeViewer($("#v3c"));
  if (!V3) { msg("Esta computadora no puede mostrar 3D (WebGL 2 no está disponible)."); return; }
  $("#v3bg").onclick = () => { const w = $("#v3wrap"); w.classList.toggle("light"); $("#v3bg").textContent = w.classList.contains("light") ? "Fondo oscuro" : "Fondo claro"; };
  let token = 0, first = true, cur = it.tgi, state = "00000000";
  const show = async tgi => {
    const my = ++token, key = tgi.split(":").join("/"); cur = tgi;
    $$("#v3sw button").forEach(b => b.classList.toggle("on", b.dataset.k === tgi));
    msg("Cargando el modelo…");
    let ms; try { ms = parseMeshes(await c3get(`/obj/${it.p}/${key}`)); } catch (e) { if (my === token) msg(e.message); return; }
    const imgs = await Promise.all(ms.map((_, i) => c3image(`/otex${i}/${it.p}/${key}/${state}`).catch(() => null)));
    if (my !== token || !V3) return;
    V3.clearParts(); let tris = 0, glass = 0;
    ms.forEach((mm, i) => { const b = !!imgs[i] && isTranslucent(imgs[i]); glass += b; tris += V3.addPart([mm], imgs[i], false, false, b); });
    if (first) { V3.fit(); first = false; } msg("");
    const noTex = imgs.filter(x => !x).length, n = $$("#v3sw button").length;
    $("#v3info").textContent = `${plural(ms.length, "malla", "mallas")}, ${Math.round(tris).toLocaleString("es")} triángulos${glass ? `, ${glass} translúcida${glass > 1 ? "s" : ""}` : ""}${noTex ? `, ${noTex} sin textura` : ""}${n > 1 ? `. ${n} colores` : ""}.`;
  };
  show(it.tgi);
  c3get(`/ost/${it.p}/${it.tgi.split(":").join("/")}`, "json").then(list => {
    const el = $("#v3st"); if (!el || list.length < 2) return;
    const unnamed = x => /^Estado \d+$/.test(x.name), named = list.filter(x => !unnamed(x)), rest = list.filter(unnamed);
    el.innerHTML = `<span class="muted" style="font-size:.9rem;margin-right:4px">Estado</span>` + named.map(x => `<button class="btn sm${x.state === state ? " primary" : ""}" data-st="${x.state}" aria-pressed="${x.state === state}">${esc(x.name)}</button>`).join("")
      + (rest.length ? `<select class="select" id="v3stx" aria-label="Otros estados" style="height:27px"><option value="">Otros estados (${rest.length})</option>${rest.map(x => `<option value="${x.state}">${esc(x.name)}</option>`).join("")}</select>` : "");
    const sx = $("#v3stx");
    const pick = st => { state = st; $$("[data-st]", el).forEach(x => { x.classList.toggle("primary", x.dataset.st === st); x.setAttribute("aria-pressed", x.dataset.st === st); }); if (sx && !rest.some(x => x.state === st)) sx.value = ""; show(cur); };
    $$("[data-st]", el).forEach(b => b.onclick = () => pick(b.dataset.st));
    if (sx) sx.onchange = () => pick(sx.value || "00000000");
  }).catch(() => {});
  try {
    const keys = await c3get(`/osw/${it.p}/${it.tgi.split(":").join("/")}`, "json");
    if (keys.length > 1 && V3) {
      const byKey = new Map(m.items.map(id => D.items.get(id)).filter(Boolean).map(x => [x.tgi, x]));
      $("#v3sw").innerHTML = keys.map((k, i) => {
        const x = byKey.get(k), t = x && x.thumb ? thumbUrl(`${x.p}/${x.thumb}`) : "";
        return `<button data-k="${k}" class="${k === it.tgi ? "on" : ""}" style="${t ? `background-image:url('${t}')` : ""}" aria-label="Color ${i + 1}" title="${esc(x ? x.short : "Color " + (i + 1))}">${t ? "" : i + 1}</button>`;
      }).join("");
      $$("#v3sw button").forEach(b => b.onclick = () => show(b.dataset.k));
    }
  } catch {}
}

const OUTFIT_CAT = ["Diario", "Formal", "Deportivo", "Para dormir", "Fiesta", "Baño", "Profesión", "Situación", "Especial", "Natación", "Calor", "Frío"];
export async function open3DSim(k, si, outfit) {
  const e = store.TR.entries[k], simName = e.sims[si] || "Sim";
  openModal(`<div class="modal-h"><h2>${esc(simName)}</h2><p>${esc(e.name)}</p></div>
   <div class="modal-b"><div class="v3wrap" id="v3wrap"><canvas id="v3c" aria-label="Vista 3D de ${esc(simName)}. Flechas para girar."></canvas><div class="v3msg" id="v3msg">Buscando las partes del atuendo…</div><div class="v3hint">Arrastrá para girar, rueda para acercar, doble clic para centrar.</div></div>
   <div id="v3out" role="group" aria-label="Atuendos" style="display:flex;gap:6px;flex-wrap:wrap;margin-top:10px"></div></div>
   <div class="modal-f"><span class="muted" id="v3info" style="font-size:.9rem"></span><div class="r"><button class="btn" id="v3bg">Fondo claro</button><button class="btn" data-close>Cerrar</button></div></div>`, { wide: true, kind: "v3" });
  const msg = t => { const el = $("#v3msg"); if (el) { el.textContent = t || ""; el.style.display = t ? "grid" : "none"; } };
  V3?.dispose(); V3 = makeViewer($("#v3c"));
  if (!V3) { msg("Esta computadora no puede mostrar 3D (WebGL 2 no está disponible)."); return; }
  $("#v3bg").onclick = () => { const w = $("#v3wrap"); w.classList.toggle("light"); $("#v3bg").textContent = w.classList.contains("light") ? "Fondo oscuro" : "Fondo claro"; };
  let o; try { o = await TAURI.core.invoke("sim_outfit", { id: e.id, sim: si, outfit: outfit ?? null }); } catch (err) { msg(String(err)); return; }
  $("#v3out").innerHTML = o.outfits.map((c, i) => `<button class="btn sm ${i === o.outfit ? "primary" : ""}" data-out="${i}" aria-pressed="${i === o.outfit}">${OUTFIT_CAT[c] || "Atuendo " + (i + 1)}</button>`).join("");
  $$("[data-out]").forEach(b => b.onclick = () => open3DSim(k, si, +b.dataset.out));
  msg(`Cargando ${plural(o.parts.length, "parte", "partes")}…`);
  let skinOk = null;
  const skinP = c3image(`/skin/${e.id}/${si}/${o.outfit}`).then(img => { skinOk = true; V3?.setSkin(img); }).catch(err => { skinOk = err.message; });
  let shown = 0, tris = 0, fromMods = 0;
  const missing = o.parts.filter(p => p.source === "missing").length;
  await Promise.all(o.parts.filter(p => p.source !== "missing").map(async p => {
    const base = (o.rig ? `/pose/${o.rig}/${o.shape}` : "") + (p.source === "mods" ? `/mesh/${p.p}/${p.key}` : `/gmesh/${p.instance}`);
    const tex = p.source === "mods" ? `/tex/${p.p}/${p.key}` : `/gtex/${p.instance}`;
    let ms; try { ms = parseMeshes(await c3get(base)); } catch { return; }
    let img = null; if (!p.skin) { try { img = await c3image(tex); } catch {} }
    if (!V3) return;
    tris += V3.addPart(ms, img, p.skin, [5, 6, 7, 8].includes(p.bodyType));
    shown++; if (p.source === "mods") fromMods++; msg("");
  }));
  await skinP; if (!V3) return;
  V3.fit(); msg(shown ? "" : "No se encontró ninguna malla para este atuendo.");
  $("#v3info").textContent = `${plural(shown, "parte", "partes")} (${fromMods} de tu CC), ${Math.round(tris).toLocaleString("es")} triángulos${missing ? `. ${plural(missing, "parte no está", "partes no están")} ni en Mods ni en el juego` : ""}${skinOk === true ? ". Piel con su tono, maquillaje y tatuajes" : `. Piel con color parejo (${skinOk})`}. Forma de cara y cuerpo: ${o.shaped} de ${plural(o.modifiers, "ajuste", "ajustes")}${o.shaped < o.modifiers ? " (el resto usa mapas de deformación, que todavía no se aplican)" : ""}.`;
}
