/* ============================== Visor 3D (WebGL) ============================== */
import { $, $$, TAURI, C3, D, store, esc, plural, thumbUrl, toast, isSimple } from "./state.js";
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
export function parseMeshes(buf) {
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
/** Aristas únicas de una malla de triángulos (para el modo alambre). */
function edgesOf(idx) {
  const seen = new Set(), out = [];
  for (let i = 0; i + 2 < idx.length; i += 3) {
    for (const [a, b] of [[idx[i], idx[i + 1]], [idx[i + 1], idx[i + 2]], [idx[i + 2], idx[i]]]) {
      const lo = Math.min(a, b), hi = Math.max(a, b), k = lo * 4194304 + hi;
      if (!seen.has(k)) { seen.add(k); out.push(lo, hi); }
    }
  }
  return new Uint32Array(out);
}

/* Escenas: fondo (clase CSS del escenario) + luces. */
const SCENES = {
  dark: { label: "Oscuro", amb: 0.42, key: 0.62, fill: 0.18, rim: 0.12, tint: [1, 1, 1], line: [0.86, 0.88, 0.94], shadow: 0.55 },
  light: { label: "Claro", amb: 0.50, key: 0.55, fill: 0.22, rim: 0.05, tint: [1, 1, 1], line: [0.16, 0.16, 0.19], shadow: 0.28 },
  warm: { label: "Exterior", amb: 0.38, key: 0.74, fill: 0.16, rim: 0.10, tint: [1.0, 0.93, 0.82], line: [0.18, 0.15, 0.13], shadow: 0.34 },
};
export const SKINS = [
  { label: "Muy clara", c: [0.96, 0.83, 0.74] }, { label: "Clara", c: [0.88, 0.71, 0.60] }, { label: "Media", c: [0.80, 0.65, 0.56] },
  { label: "Morena", c: [0.60, 0.43, 0.32] }, { label: "Oscura", c: [0.38, 0.26, 0.20] },
];
const CLAY = [0.74, 0.72, 0.69];
/* Encuadres por zona (fracciones de la altura), según las proporciones de cada edad. */
const ZONE_FR = {
  adult: { body: [0, 1], face: [0.84, 1.0], torso: [0.48, 0.86], legs: [0.06, 0.56], feet: [-0.01, 0.13] },
  child: { body: [0, 1], face: [0.78, 1.0], torso: [0.44, 0.82], legs: [0.05, 0.52], feet: [-0.01, 0.14] },
  small: { body: [0, 1], face: [0.66, 1.0], torso: [0.36, 0.74], legs: [0.04, 0.44], feet: [-0.01, 0.15] },
};
const zoneSet = set => set === "cu" ? "child" : set === "pu" || set === "iu" ? "small" : "adult";

export function makeViewer(canvas) {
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
  // uMode: 0 normal, 1 arcilla (sin textura), 2 color plano (líneas), 3 sombra del piso.
  gl.attachShader(prog, sh(gl.FRAGMENT_SHADER, `#version 300 es
precision mediump float;in vec3 vN;in vec2 vT;in vec3 vP;uniform sampler2D uTex;uniform bool uHasTex;uniform vec3 uEye;uniform vec3 uColor;uniform bool uOnSkin;uniform sampler2D uSkin;uniform bool uHasSkin;uniform bool uIsSkin;uniform bool uBlend;
uniform int uMode;uniform vec3 uFlat;uniform float uAlpha;uniform vec4 uLight;uniform vec3 uTint;uniform vec3 uSkinC;uniform bool uOpaque;out vec4 o;
void main(){
 if(uMode==2){o=vec4(uFlat,uAlpha);return;}
 if(uMode==3){float r=length(vT);if(r>1.)discard;o=vec4(0.,0.,0.,uAlpha*pow(1.-r,1.6));return;}
 vec3 skin=uHasSkin?texture(uSkin,vT).rgb:uSkinC;bool tex=uHasTex&&uMode==0;
 vec4 c=tex?texture(uTex,vT):vec4(uIsSkin?skin:uColor,1.);if(uOpaque)c.a=1.;
 if(uMode==1&&!uIsSkin&&!uOnSkin)c.rgb=uColor;
 if(uOnSkin&&tex)c=vec4(mix(skin,c.rgb,c.a),1.);else if(uBlend){if(c.a<.02)discard;}else if(tex&&c.a<.4)discard;
 vec3 n=normalize(vN);if(!gl_FrontFacing)n=-n;vec3 v=normalize(uEye-vP);
 float key=max(dot(n,normalize(vec3(.5,.8,.7))),0.),fill=max(dot(n,normalize(vec3(-.6,.3,-.4))),0.);
 float rim=pow(1.-max(dot(n,v),0.),3.);
 o=vec4(c.rgb*(uLight.x+uLight.y*key*uTint+uLight.z*fill)+rim*uLight.w,uBlend?max(c.a,.12):1.);}`));
  gl.linkProgram(prog); gl.useProgram(prog);
  const U = n => gl.getUniformLocation(prog, n);
  const loc = {
    p: gl.getAttribLocation(prog, "aP"), n: gl.getAttribLocation(prog, "aN"), t: gl.getAttribLocation(prog, "aT"),
    mvp: U("uMVP"), has: U("uHasTex"), eye: U("uEye"), color: U("uColor"), onSkin: U("uOnSkin"), skin: U("uSkin"),
    hasSkin: U("uHasSkin"), isSkin: U("uIsSkin"), blend: U("uBlend"), mode: U("uMode"), flat: U("uFlat"), alpha: U("uAlpha"),
    light: U("uLight"), tint: U("uTint"), skinC: U("uSkinC"), opaque: U("uOpaque"),
  };
  gl.uniform1i(U("uTex"), 0); gl.uniform1i(loc.skin, 1);
  const st = {
    meshes: [], base: [], parts: [], showBase: true, tex: null, skin: null, onSkin: false,
    yaw: 0.5, pitch: 0.1, dist: 3, center: [0, 1, 0], radius: 1, lo: [0, 0, 0], hi: [0, 2, 0], raf: 0,
    mode: "tex", raw: false, zones: ZONE_FR.adult, scene: SCENES.dark, floor: true, skinC: SKINS[2].c, spin: false, anim: null, listeners: [],
  };
  // Piso: un cuadrado con coordenadas -1..1 para dibujar una sombra suave y redonda.
  const floor = (() => {
    const vao = gl.createVertexArray(); gl.bindVertexArray(vao);
    const b = (data, attr, size) => { const x = gl.createBuffer(); gl.bindBuffer(gl.ARRAY_BUFFER, x); gl.bufferData(gl.ARRAY_BUFFER, data, gl.STATIC_DRAW); gl.enableVertexAttribArray(attr); gl.vertexAttribPointer(attr, size, gl.FLOAT, false, 0, 0); };
    b(new Float32Array([-1, 0, -1, 1, 0, -1, 1, 0, 1, -1, 0, 1]), loc.p, 3);
    b(new Float32Array([0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0]), loc.n, 3);
    b(new Float32Array([-1, -1, 1, -1, 1, 1, -1, 1]), loc.t, 2);
    const ib = gl.createBuffer(); gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, ib); gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, new Uint32Array([0, 1, 2, 0, 2, 3]), gl.STATIC_DRAW);
    gl.bindVertexArray(null);
    return vao;
  })();
  const eyePos = () => {
    const c = st.center;
    return [c[0] + st.dist * Math.cos(st.pitch) * Math.sin(st.yaw), c[1] + st.dist * Math.sin(st.pitch), c[2] + st.dist * Math.cos(st.pitch) * Math.cos(st.yaw)];
  };
  const lines = m => { if (!m.lines) { const e = edgesOf(m.idx); m.lines = gl.createBuffer(); gl.bindVertexArray(m.vao); gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, m.lines); gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, e, gl.STATIC_DRAW); gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, m.ib); gl.bindVertexArray(null); m.lineCount = e.length; } return m; };
  const drawTris = m => { gl.bindVertexArray(m.vao); gl.drawElements(gl.TRIANGLES, m.count, gl.UNSIGNED_INT, 0); };
  const drawLines = m => { lines(m); gl.bindVertexArray(m.vao); gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, m.lines); gl.drawElements(gl.LINES, m.lineCount, gl.UNSIGNED_INT, 0); gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, m.ib); };
  const draw = () => {
    if (st.raf) cancelAnimationFrame(st.raf); // snapshot() dibuja sin esperar el turno
    st.raf = 0;
    if (st.anim) {
      const a = st.anim, t = Math.min(1, (performance.now() - a.t0) / a.ms), e = 1 - Math.pow(1 - t, 3);
      for (const k of ["yaw", "pitch", "dist"]) st[k] = a.from[k] + (a.to[k] - a.from[k]) * e;
      st.center = a.from.center.map((v, i) => v + (a.to.center[i] - v) * e);
      if (t >= 1) st.anim = null;
    } else if (st.spin) st.yaw += 0.006;
    const w = canvas.clientWidth, h = canvas.clientHeight, dpr = devicePixelRatio || 1;
    if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) { canvas.width = Math.round(w * dpr); canvas.height = Math.round(h * dpr); }
    gl.viewport(0, 0, canvas.width, canvas.height); gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.enable(gl.DEPTH_TEST); gl.depthFunc(gl.LEQUAL); gl.disable(gl.CULL_FACE);
    const eye = eyePos(), sc = st.scene;
    gl.uniformMatrix4fv(loc.mvp, false, m4mul(m4persp(0.6, w / Math.max(h, 1), st.radius * 0.02, st.radius * 40), m4look(eye, st.center)));
    gl.uniform3fv(loc.eye, eye); gl.uniform4f(loc.light, sc.amb, sc.key, sc.fill, sc.rim); gl.uniform3fv(loc.tint, sc.tint); gl.uniform3fv(loc.skinC, st.skinC);
    gl.uniform1i(loc.mode, 0); gl.uniform1i(loc.isSkin, 0); gl.uniform1i(loc.blend, 0);
    // Sombra del piso, debajo de todo.
    if (st.floor) {
      const s = st.radius * 0.75, y = st.lo[1], cx = (st.lo[0] + st.hi[0]) / 2, cz = (st.lo[2] + st.hi[2]) / 2;
      const mvpF = m4mul(m4mul(m4persp(0.6, w / Math.max(h, 1), st.radius * 0.02, st.radius * 40), m4look(eye, st.center)), new Float32Array([s, 0, 0, 0, 0, 1, 0, 0, 0, 0, s, 0, cx, y, cz, 1]));
      gl.uniformMatrix4fv(loc.mvp, false, mvpF); gl.uniform1i(loc.mode, 3); gl.uniform1f(loc.alpha, sc.shadow);
      gl.enable(gl.BLEND); gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA); gl.depthMask(false);
      gl.bindVertexArray(floor); gl.drawElements(gl.TRIANGLES, 6, gl.UNSIGNED_INT, 0);
      gl.disable(gl.BLEND); gl.depthMask(true); gl.uniform1i(loc.mode, 0);
      gl.uniformMatrix4fv(loc.mvp, false, m4mul(m4persp(0.6, w / Math.max(h, 1), st.radius * 0.02, st.radius * 40), m4look(eye, st.center)));
    }
    const wireOnly = st.mode === "wire", wired = st.mode === "wire" || st.mode === "texwire";
    const fillMode = st.mode === "clay" ? 1 : 0;
    if (wireOnly) gl.colorMask(false, false, false, false);
    if (wired) { gl.enable(gl.POLYGON_OFFSET_FILL); gl.polygonOffset(1, 1); }
    gl.uniform1i(loc.mode, fillMode);
    if (st.showBase) { gl.uniform1i(loc.has, 0); gl.uniform1i(loc.isSkin, 1); st.base.forEach(drawTris); gl.uniform1i(loc.isSkin, 0); }
    const onSkin = st.onSkin && !!st.tex && !st.raw;
    gl.uniform1i(loc.onSkin, onSkin && fillMode === 0 ? 1 : 0); gl.uniform1i(loc.opaque, st.raw ? 1 : 0);
    gl.uniform3fv(loc.color, fillMode ? CLAY : [0.72, 0.74, 0.78]);
    gl.uniform1i(loc.has, st.tex ? 1 : 0);
    if (st.tex) { gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, st.tex); }
    st.meshes.forEach(drawTris);
    gl.uniform1i(loc.onSkin, 0); gl.uniform1i(loc.opaque, 0);
    gl.uniform1i(loc.hasSkin, st.skin ? 1 : 0);
    if (st.skin) { gl.activeTexture(gl.TEXTURE1); gl.bindTexture(gl.TEXTURE_2D, st.skin); gl.activeTexture(gl.TEXTURE0); }
    const order = [...st.parts.filter(p => !p.blend), ...st.parts.filter(p => p.blend)];
    for (const p of order) {
      gl.uniform1i(loc.onSkin, p.onSkin && fillMode === 0 ? 1 : 0); gl.uniform1i(loc.isSkin, p.skin ? 1 : 0); gl.uniform1i(loc.blend, p.blend && !wireOnly ? 1 : 0);
      if (p.blend && !wireOnly) { gl.enable(gl.BLEND); gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA); gl.depthMask(false); }
      else { gl.disable(gl.BLEND); gl.depthMask(true); }
      if (p.skin || !p.tex) { gl.uniform1i(loc.has, 0); gl.uniform3fv(loc.color, fillMode ? CLAY : [0.72, 0.74, 0.78]); }
      else { gl.uniform1i(loc.has, 1); gl.uniform3fv(loc.color, fillMode ? CLAY : [0.80, 0.65, 0.56]); gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, p.tex); }
      p.arr.forEach(drawTris);
    }
    gl.disable(gl.BLEND); gl.depthMask(true); gl.uniform1i(loc.blend, 0); gl.uniform1i(loc.onSkin, 0); gl.uniform1i(loc.isSkin, 0); gl.uniform1i(loc.hasSkin, 0);
    gl.colorMask(true, true, true, true); gl.disable(gl.POLYGON_OFFSET_FILL);
    if (wired) {
      gl.uniform1i(loc.mode, 2); gl.uniform3fv(loc.flat, sc.line); gl.uniform1f(loc.alpha, wireOnly ? 0.9 : 0.35);
      gl.enable(gl.BLEND); gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA); gl.depthMask(false);
      st.meshes.forEach(drawLines); st.parts.forEach(p => p.arr.forEach(drawLines));
      if (st.showBase && wireOnly) { gl.uniform1f(loc.alpha, 0.18); st.base.forEach(drawLines); }
      gl.disable(gl.BLEND); gl.depthMask(true); gl.uniform1i(loc.mode, 0);
    }
    if (st.anim || (st.spin && canvas.offsetParent)) st.raf = requestAnimationFrame(draw); // con la ventana cerrada no gira
    st.listeners.forEach(f => f(st));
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
    return { vao, bufs, ib, idx: m.idx, count: m.idx.length, verts: m.pos.length / 3, lo, hi, lines: null, lineCount: 0 };
  });
  const free = arr => arr.forEach(m => { gl.deleteVertexArray(m.vao); m.bufs.forEach(b => gl.deleteBuffer(b)); if (m.lines) gl.deleteBuffer(m.lines); });
  const bounds = list => {
    if (!list.length) return null;
    return { lo: [0, 1, 2].map(k => Math.min(...list.map(m => m.lo[k]))), hi: [0, 1, 2].map(k => Math.max(...list.map(m => m.hi[k]))) };
  };
  const home = () => ({ yaw: 0.5, pitch: 0.1, dist: st.radius / Math.tan(0.3) * 1.08, center: [0, 1, 2].map(k => (st.lo[k] + st.hi[k]) / 2) });
  const moveTo = (to, ms = 380) => {
    const from = { yaw: st.yaw, pitch: st.pitch, dist: st.dist, center: st.center.slice() };
    // Girar por el camino corto.
    const ty = to.yaw ?? from.yaw, d = ((ty - from.yaw) % (2 * Math.PI) + 3 * Math.PI) % (2 * Math.PI) - Math.PI;
    to = { ...from, ...to, yaw: from.yaw + d };
    if (matchMedia("(prefers-reduced-motion: reduce)").matches || document.documentElement.dataset.reduceMotion === "1") ms = 1;
    st.anim = { from, to, t0: performance.now(), ms }; req();
  };
  const frame = () => {
    const b = bounds([...st.meshes, ...(st.showBase ? st.base : []), ...st.parts.flatMap(p => p.arr)]);
    if (!b) return;
    st.lo = b.lo; st.hi = b.hi;
    st.radius = Math.max(0.05, Math.hypot(b.hi[0] - b.lo[0], b.hi[1] - b.lo[1], b.hi[2] - b.lo[2]) / 2);
    const h = home(); Object.assign(st, h); st.anim = null; req();
  };
  const tex2d = (img, unit = 0) => {
    const t = gl.createTexture(); gl.activeTexture(unit ? gl.TEXTURE1 : gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, t);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, img); gl.generateMipmap(gl.TEXTURE_2D);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.activeTexture(gl.TEXTURE0);
    return t;
  };
  const api = {
    setMeshes(list, onSkin, keepCamera) {
      free(st.meshes); st.meshes = mk(list); st.onSkin = !!onSkin;
      if (!keepCamera) frame(); else req();
      return { verts: list.reduce((a, m) => a + m.pos.length / 3, 0), tris: list.reduce((a, m) => a + m.idx.length / 3, 0), meshes: list.length };
    },
    setBase(list) { free(st.base); st.base = mk(list); frame(); },
    clearParts() { st.parts.forEach(p => { free(p.arr); if (p.tex) gl.deleteTexture(p.tex); }); st.parts = []; req(); },
    addPart(list, img, skin, onSkin, blend) {
      const p = { arr: mk(list), tex: img && !skin ? tex2d(img) : null, skin, onSkin, blend: !!blend };
      st.parts.push(p); req();
      return p.arr.reduce((a, m) => a + m.count / 3, 0);
    },
    setSkin(img) { if (st.skin) gl.deleteTexture(st.skin); st.skin = img ? tex2d(img, 1) : null; req(); },
    /** Mostrar la textura tal cual (canales de relieve y brillo): opaca y sin mezclar con la piel. */
    setRaw(on) { st.raw = !!on; req(); },
    setTexture(img) { if (st.tex) gl.deleteTexture(st.tex); st.tex = img ? tex2d(img) : null; req(); },
    fit() { frame(); },
    showBase(on) { st.showBase = on; frame(); },
    hasBase: () => st.base.length > 0,
    reset() { moveTo(home()); },
    /** Encuadre por zona del cuerpo (fracciones de la altura del maniquí o del modelo). */
    zone(name) {
      const b = bounds(st.base.length && st.showBase ? st.base : [...st.meshes, ...st.parts.flatMap(p => p.arr)]) || { lo: st.lo, hi: st.hi };
      const Z = st.zones[name] || [0, 1];
      const H = b.hi[1] - b.lo[1], y0 = b.lo[1] + H * Z[0], y1 = b.lo[1] + H * Z[1], half = Math.max((y1 - y0) / 2, st.radius * 0.08);
      const cx = (b.lo[0] + b.hi[0]) / 2, cz = (b.lo[2] + b.hi[2]) / 2;
      moveTo({ center: [cx, (y0 + y1) / 2, cz], dist: half / Math.tan(0.3) * 1.25, pitch: name === "feet" ? 0.25 : 0.06 });
    },
    setZones(kind) { st.zones = ZONE_FR[kind] || ZONE_FR.adult; },
    view(yaw) { moveTo({ yaw, pitch: 0.06 }); },
    setMode(m) { st.mode = m; req(); },
    setScene(k) { st.scene = SCENES[k] || SCENES.dark; req(); },
    setFloor(on) { st.floor = on; req(); },
    setSkinColor(c) { st.skinC = c; req(); },
    setSpin(on) { st.spin = on; req(); },
    onDraw(f) { st.listeners.push(f); },
    angle: () => st.yaw,
    /** Cámara actual y fijarla sin animación (para comparar dos visores a la vez). */
    getCam: () => ({ yaw: st.yaw, pitch: st.pitch, dist: st.dist, center: st.center.slice() }),
    setCam(c) {
      if (st.yaw === c.yaw && st.pitch === c.pitch && st.dist === c.dist && st.center.every((x, i) => x === c.center[i])) return;
      st.anim = null; st.yaw = c.yaw; st.pitch = c.pitch; st.dist = c.dist; st.center = c.center.slice(); req();
    },
    /** PNG del cuadro actual con fondo transparente. */
    snapshot() { return new Promise(ok => { draw(); canvas.toBlob(ok, "image/png"); }); },
    dispose() { st.listeners = []; st.spin = false; st.anim = null; st.meshes = []; const l = gl.getExtension("WEBGL_lose_context"); if (l) l.loseContext(); },
  };
  let drag = null;
  canvas.oncontextmenu = e => e.preventDefault();
  canvas.onpointerdown = e => { drag = { x: e.clientX, y: e.clientY, pan: e.button === 2 || e.button === 1 || e.shiftKey }; st.anim = null; canvas.setPointerCapture(e.pointerId); };
  canvas.onpointermove = e => {
    if (!drag) return;
    const dx = e.clientX - drag.x, dy = e.clientY - drag.y;
    if (drag.pan) {
      const eye = eyePos(), z = norm3([eye[0] - st.center[0], eye[1] - st.center[1], eye[2] - st.center[2]]), x = norm3(cross3([0, 1, 0], z)), y = cross3(z, x);
      const k = st.dist * 0.0016;
      st.center = st.center.map((v, i) => v - x[i] * dx * k + y[i] * dy * k);
    } else {
      st.yaw -= dx * 0.01; st.pitch = Math.max(-1.4, Math.min(1.4, st.pitch + dy * 0.01));
    }
    drag.x = e.clientX; drag.y = e.clientY; req();
  };
  canvas.onpointerup = () => drag = null;
  canvas.onwheel = e => { e.preventDefault(); st.anim = null; st.dist = Math.max(st.radius * 0.12, Math.min(st.radius * 10, st.dist * (e.deltaY > 0 ? 1.12 : 0.89))); req(); };
  canvas.ondblclick = () => api.reset();
  canvas.tabIndex = 0;
  canvas.onkeydown = e => { const k = { ArrowLeft: [0.15, 0], ArrowRight: [-0.15, 0], ArrowUp: [0, 0.1], ArrowDown: [0, -0.1] }[e.key]; if (k) { e.preventDefault(); e.stopPropagation(); st.anim = null; st.yaw += k[0]; st.pitch = Math.max(-1.4, Math.min(1.4, st.pitch + k[1])); req(); } };
  new ResizeObserver(req).observe(canvas);
  return api;
}
export async function c3get(path, kind) {
  const r = await fetch(C3 + path, { cache: "no-store" });
  if (!r.ok) throw new Error(await r.text());
  return kind === "json" ? r.json() : r.arrayBuffer();
}
export function c3image(path) {
  return new Promise((ok, bad) => {
    const im = new Image(); im.crossOrigin = "anonymous";
    im.onload = () => ok(im);
    im.onerror = () => fetch(C3 + path).then(r => r.text()).then(t => bad(new Error(t || "Sin textura"))).catch(() => bad(new Error("Sin textura")));
    im.src = C3 + path;
  });
}
export function isTranslucent(img) {
  try {
    const c = document.createElement("canvas"), w = c.width = 64, h = c.height = 64, g = c.getContext("2d", { willReadFrequently: true });
    g.drawImage(img, 0, 0, w, h);
    const d = g.getImageData(0, 0, w, h).data; let mid = 0, seen = 0;
    for (let i = 3; i < d.length; i += 4) { if (d[i] > 8) { seen++; if (d[i] < 215) mid++; } }
    return seen > 0 && mid / seen > 0.25;
  } catch { return false; }
}

/** Nombre aproximado de un color (#RRGGBB) en palabras simples. */
export function colorName(hex) {
  const m = /^#?([0-9a-f]{6})$/i.exec(hex || ""); if (!m) return "Color";
  const n = parseInt(m[1], 16), r = (n >> 16) / 255, g = (n >> 8 & 255) / 255, b = (n & 255) / 255;
  const mx = Math.max(r, g, b), mn = Math.min(r, g, b), l = (mx + mn) / 2, d = mx - mn;
  const s = d === 0 ? 0 : d / (1 - Math.abs(2 * l - 1));
  if (s < 0.14 || d < 0.06) return l > 0.9 ? "Blanco" : l > 0.68 ? "Gris claro" : l > 0.4 ? "Gris" : l > 0.16 ? "Gris oscuro" : "Negro";
  let h = mx === r ? ((g - b) / d) % 6 : mx === g ? (b - r) / d + 2 : (r - g) / d + 4; h = (h * 60 + 360) % 360;
  let base = h < 14 || h >= 345 ? "Rojo" : h < 40 ? "Naranja" : h < 66 ? "Amarillo" : h < 160 ? "Verde" : h < 195 ? "Turquesa" : h < 255 ? "Azul" : h < 290 ? "Violeta" : "Rosa";
  if ((base === "Naranja" || base === "Rojo" || base === "Amarillo") && l < 0.42 && s < 0.75) base = "Marrón";
  if (base === "Amarillo" && l < 0.45) return "Mostaza";
  if (base === "Azul" && l > 0.68) return "Celeste";
  if (base === "Rojo" && l > 0.68) return "Rosa" + (l > 0.85 ? " claro" : "");
  if (base === "Naranja" && l > 0.72) return "Durazno";
  return base + (l < 0.26 ? " oscuro" : l > 0.76 ? " claro" : "");
}

/** Qué tan pesada es una malla para el juego, según su tipo (umbrales orientativos). */
function weightOf(tris, bodyType) {
  const [a, b] = { [-2]: [45000, 110000], 2: [15000, 40000], 5: [9000, 28000], 6: [7000, 22000], 7: [7000, 22000], 8: [5000, 15000] }[bodyType] || [3500, 12000];
  return tris < a ? { lvl: 0, word: "liviana", pct: Math.max(8, tris / a * 33) } : tris < b ? { lvl: 1, word: "normal", pct: 33 + (tris - a) / (b - a) * 33 } : { lvl: 2, word: "pesada", pct: Math.min(100, 66 + (tris - b) / b * 34) };
}

/* ------------------------------ Carcasa del visor ampliado ------------------------------ */
const ZONES = [["body", "Cuerpo"], ["face", "Cara"], ["torso", "Torso"], ["legs", "Piernas"], ["feet", "Pies"]];
const VIEWS = [[0, "Frente"], [Math.PI / 2, "Costado"], [Math.PI, "Atrás"]];
const MODES = [["tex", "Textura", "Con sus colores y texturas"], ["clay", "Arcilla", "Solo la forma, sin colores"], ["wire", "Alambre", "La malla: cada línea es un borde de triángulo"], ["texwire", "Textura + alambre", "Colores con la malla encima"]];
const VPREF_KEY = "modshelf-visor";
const VP = (() => { try { return { scene: "dark", floor: true, skin: 2, mode: "tex", ...JSON.parse(localStorage.getItem(VPREF_KEY) || "{}") }; } catch { return { scene: "dark", floor: true, skin: 2, mode: "tex" }; } })();
const saveVP = () => { try { localStorage.setItem(VPREF_KEY, JSON.stringify(VP)); } catch {} };

function shellHTML({ title, sub, file, human, sideExtra = "", strip = "", stripLabel = "Colores" }) {
  const seg = (attr, list, cur) => list.map(([v, l, t]) => `<button ${attr}="${v}" aria-pressed="${v === cur}"${t ? ` title="${esc(t)}"` : ""}>${l}</button>`).join("");
  return `<div class="vx">
  <div class="vx-top">
    <div class="vx-title"><h2>${esc(title)}</h2><p>${esc(sub)}${file ? `<span class="adv"> · ${esc(file)}</span>` : ""}</p></div>
    <div class="vx-tools">
      <div class="seg-group adv" role="group" aria-label="Modo de vista">${seg("data-vmode", MODES, VP.mode)}</div>
      <div class="seg-group simple" role="group" aria-label="Modo de vista">${seg("data-vmode", MODES.slice(0, 2), VP.mode === "clay" ? "clay" : "tex")}</div>
      <div class="seg-group" role="group" aria-label="Vista">${VIEWS.map(([y, l]) => `<button data-vview="${y}" aria-pressed="false">${l}</button>`).join("")}</div>
      <button class="btn sm" id="vxSpin" aria-pressed="false" title="Girar solo (G)">Girar solo</button>
      <button class="btn sm" id="vxReset" title="Volver al encuadre inicial (R o doble clic)">Centrar</button>
      <button class="btn sm" id="vxCopy" title="Copiar la imagen al portapapeles">Copiar imagen</button>
      <button class="btn sm" id="vxSave" title="Guardar la imagen como PNG con fondo transparente">Guardar PNG</button>
      <button class="btn sm" data-close>Cerrar</button>
    </div>
  </div>
  <div class="vx-main${human ? "" : " noframes"}">
    ${human ? `<nav class="vx-frames" aria-label="Encuadres">${ZONES.map(([z, l], i) => `<button data-vzone="${z}" aria-pressed="${i === 0}"><span>${l}</span><kbd>${i + 1}</kbd></button>`).join("")}</nav>` : ""}
    <div class="v3wrap vx-stage scene-${VP.scene}" id="v3wrap">
      <canvas id="v3c" aria-label="Vista 3D de ${esc(title)}. Flechas para girar."></canvas>
      <div class="v3msg" id="v3msg">Cargando…</div>
      <div class="v3hint simple">Arrastrá para girar · rueda para acercar · doble clic para centrar</div>
      <div class="v3hint adv">Arrastrar: girar · Clic derecho o Mayús: mover · Rueda: acercar · 1–5 encuadres · R centrar · G girar solo</div>
      <div class="vx-angle adv" id="vxAngle" aria-hidden="true"></div>
    </div>
    <aside class="vx-side">
      ${sideExtra}
      <section class="vx-sec"><h3>Escena</h3>
        <div class="seg-group vx-full" role="group" aria-label="Escena">${Object.entries(SCENES).map(([k, s]) => `<button data-vscene="${k}" aria-pressed="${k === VP.scene}">${s.label}</button>`).join("")}</div>
        <label class="vx-check"><input type="checkbox" id="vxFloor" ${VP.floor ? "checked" : ""}> Sombra en el piso</label>
      </section>
      <section class="vx-sec" id="vxWeight" hidden></section>
    </aside>
  </div>
  <div class="vx-strip" id="vxStrip" role="group" aria-label="${esc(stripLabel)}">${strip}</div>
</div>`;
}

let V3 = null;
/** Abre el visor ampliado y conecta los controles comunes. Devuelve null si no hay WebGL 2. */
function openShell(o) {
  openModal(shellHTML(o), { kind: "v3x" });
  const msg = t => { const el = $("#v3msg"); if (el) { el.textContent = t || ""; el.style.display = t ? "grid" : "none"; } };
  CMP.forEach(x => x.dispose()); CMP = [];
  V3?.dispose(); V3 = makeViewer($("#v3c"));
  if (!V3) { msg("Esta computadora no puede mostrar 3D (WebGL 2 no está disponible)."); return { msg, v: null }; }
  const v = V3, wrap = $("#v3wrap");
  v.setScene(VP.scene); v.setFloor(VP.floor);
  const mode = isSimple() && (VP.mode === "wire" || VP.mode === "texwire") ? "tex" : VP.mode;
  v.setMode(mode);
  const press = (sel, on) => $$(sel).forEach(b => b.setAttribute("aria-pressed", on(b)));
  $$("[data-vmode]").forEach(b => b.onclick = () => { VP.mode = b.dataset.vmode; saveVP(); v.setMode(VP.mode); press("[data-vmode]", x => x.dataset.vmode === VP.mode); });
  $$("[data-vscene]").forEach(b => b.onclick = () => {
    VP.scene = b.dataset.vscene; saveVP(); v.setScene(VP.scene);
    wrap.className = wrap.className.replace(/scene-\w+/, "scene-" + VP.scene);
    press("[data-vscene]", x => x.dataset.vscene === VP.scene);
  });
  $("#vxFloor").onchange = e => { VP.floor = e.target.checked; saveVP(); v.setFloor(VP.floor); };
  const zone = z => { v.zone(z); press("[data-vzone]", x => x.dataset.vzone === z); press("[data-vview]", () => false); };
  $$("[data-vzone]").forEach(b => b.onclick = () => zone(b.dataset.vzone));
  $$("[data-vview]").forEach(b => b.onclick = () => { v.view(+b.dataset.vview); press("[data-vview]", x => x === b); });
  const spin = $("#vxSpin");
  spin.onclick = () => { const on = spin.getAttribute("aria-pressed") !== "true"; spin.setAttribute("aria-pressed", on); v.setSpin(on); };
  $("#vxReset").onclick = () => { v.reset(); press("[data-vzone]", x => x.dataset.vzone === "body"); press("[data-vview]", () => false); };
  const shot = async () => { const b = await v.snapshot(); if (!b) throw new Error("No se pudo generar la imagen."); return b; };
  $("#vxCopy").onclick = async () => {
    try { await navigator.clipboard.write([new ClipboardItem({ "image/png": shot() })]); toast("Imagen copiada al portapapeles"); }
    catch (e) { toast("No se pudo copiar la imagen: " + (e.message || e)); }
  };
  $("#vxSave").onclick = async () => {
    try {
      const url = URL.createObjectURL(await shot()), a = document.createElement("a");
      a.href = url; a.download = (o.title || "modshelf").replace(/[\\/:*?"<>|]+/g, " ").trim().slice(0, 80) + ".png";
      document.body.appendChild(a); a.click(); a.remove(); setTimeout(() => URL.revokeObjectURL(url), 4000);
      toast("Imagen guardada en tu carpeta Descargas");
    } catch (e) { toast("No se pudo guardar la imagen: " + (e.message || e)); }
  };
  const ang = $("#vxAngle");
  if (ang) v.onDraw(st => { const deg = Math.round(((-st.yaw * 180 / Math.PI) % 360 + 540) % 360 - 180); ang.textContent = deg === 0 ? "Frente" : `${deg > 0 ? "Derecha" : "Izquierda"} ${Math.abs(deg)}°`; });
  $("#modal").onkeydown = e => {
    if (e.ctrlKey || e.metaKey || e.altKey || ["INPUT", "SELECT", "TEXTAREA"].includes(e.target.tagName)) return;
    const k = e.key.toLowerCase();
    if (/^[1-5]$/.test(k) && $(`[data-vzone="${ZONES[+k - 1][0]}"]`)) { e.preventDefault(); zone(ZONES[+k - 1][0]); }
    else if (k === "r") { e.preventDefault(); $("#vxReset").click(); }
    else if (k === "g") { e.preventDefault(); spin.click(); }
    else if (k === "pagedown" || k === "pageup") { const st = $("#vxStrip"); const btn = st && st.querySelector(k === "pagedown" ? "[data-vnext]" : "[data-vprev]"); if (btn) { e.preventDefault(); btn.click(); } }
  };
  return { msg, v };
}

function showWeight({ tris, verts, meshes, bodyType, kind = "prenda", texPx }) {
  const el = $("#vxWeight"); if (!el) return;
  const w = weightOf(tris, bodyType), f = n => Math.round(n).toLocaleString("es-AR");
  const nounA = kind === "prenda" ? "una prenda" : kind === "objeto" ? "un objeto" : "un atuendo";
  el.hidden = false;
  el.innerHTML = `<h3>Peso del modelo</h3>
   <p class="vx-w-q simple">¿Hace lento el juego? <b>${w.lvl === 2 ? "Puede ser" : "No"}</b>, es ${nounA} ${kind === "prenda" || w.lvl === 1 ? w.word : w.word.replace(/a$/, "o")}.</p>
   <div class="vx-bar" role="img" aria-label="Peso: ${w.word}"><span class="lvl${w.lvl}" style="width:${w.pct.toFixed(0)}%"></span></div>
   <div class="vx-bar-l"><span>Liviana</span><span>Normal</span><span>Pesada</span></div>
   <dl class="vx-dl adv"><dt>Triángulos</dt><dd>${f(tris)}</dd><dt>Vértices</dt><dd>${f(verts)}</dd><dt>Mallas</dt><dd>${f(meshes)}</dd>${texPx ? `<dt>Textura (vista)</dt><dd>${texPx}</dd>` : ""}</dl>
   <p class="vx-note adv">Referencia orientativa para este tipo de ${kind}. La vista muestra texturas de hasta 1024 px.</p>`;
}

/* ------------------------------ Prendas (CAS) ------------------------------ */
export async function open3D(it) {
  const m = D.merges.get(it.merge), key = it.tgi.split(":").join("/");
  const side = `<section class="vx-sec" id="vxBody"><h3>Maniquí</h3>
     <label class="vx-check"><input type="checkbox" id="vxShowBody" checked> Mostrar el cuerpo</label>
     <div class="vx-gender" id="vxGender" hidden><span class="muted">Cuerpo</span><div class="seg-group" role="group" aria-label="Cuerpo"><button data-vset="yf" aria-pressed="true">Mujer</button><button data-vset="ym" aria-pressed="false">Hombre</button></div></div>
     <div class="vx-skins" role="group" aria-label="Tono de piel"><span class="muted">Tono de piel</span><div>${SKINS.map((s, i) => `<button data-vskin="${i}" aria-pressed="${i === VP.skin}" title="${s.label}" aria-label="Piel ${s.label}" style="background:rgb(${s.c.map(x => Math.round(x * 255)).join(",")})"></button>`).join("")}</div></div>
   </section>
   <section class="vx-sec" id="vxPoseSec"><h3>Pose</h3>
     <div class="seg-group vx-poses" role="group" aria-label="Pose" id="vxPose">${POSES.map(([k, n]) => `<button data-vpose="${k}" aria-pressed="${(VP.pose || "ref") === k}">${n}</button>`).join("")}</div>
     <p class="vx-note">«Brazos abiertos» es como viene la prenda; las otras poses sirven para ver mangas, axilas y cómo cae la tela.</p>
   </section>
   <section class="vx-sec" id="vxTry"><h3>Probador</h3><p class="vx-note">Combiná esta prenda con otras de tu biblioteca.</p><div class="vx-try" id="vxTryRows"></div></section>
   <section class="vx-sec adv" id="vxMesh"><h3>Malla y texturas</h3>
     <div class="vx-row"><span class="muted">Nivel de detalle</span><div class="seg-group" role="group" aria-label="Nivel de detalle" id="vxLod"><button aria-pressed="true" data-vlod="0">LOD 0</button></div></div>
     <div class="vx-row"><span class="muted">Canal</span><div class="seg-group" role="group" aria-label="Canal de textura"><button data-vch="tex" aria-pressed="true">Color</button><button data-vch="ntex" aria-pressed="false" disabled>Relieve</button><button data-vch="stex" aria-pressed="false" disabled>Brillo</button></div></div>
     <p class="vx-note" id="vxLodNote">El nivel 0 es el que se ve de cerca en el juego.</p>
   </section>`;
  const strip = `<button class="btn sm vx-arrow" data-vprev aria-label="Color anterior (Re Pág)">‹</button><div class="vx-sw" id="vxSw"></div><button class="btn sm vx-arrow" data-vnext aria-label="Color siguiente (Av Pág)">›</button><span class="vx-swname" id="vxSwName"></span>`;
  const { msg, v } = openShell({ title: it.short, sub: it.cat, file: m.name, human: true, sideExtra: side, strip });
  if (!v) return;
  let sw = [], info = {};
  try { info = await c3get(`/swatches/${it.p}/${key}`, "json"); sw = info.swatches; } catch { sw = [{ key }]; }
  const ag = info.ageGender || 0, adult = !!(ag & 0x78), both = (ag & 0x1000) && (ag & 0x2000);
  let set = setOfAg(ag);
  const tryOn = {};
  const skipOf = () => [...new Set([info.bodyType, ...Object.keys(tryOn).map(Number)].flatMap(bt => SKIP[bt] || []))];
  const pre = () => VP.pose && VP.pose !== "ref" && set ? `/pose/${RIG_OF[set]}${VP.pose === "relax" ? "" : "~" + VP.pose}/-` : "";
  const onSkin = [5, 6, 7, 8].includes(info.bodyType);
  const showBody = $("#vxShowBody");
  v.setSkinColor(SKINS[VP.skin]?.c || SKINS[2].c);
  let baseTok = 0;
  const loadBase = () => {
    const my = ++baseTok;
    v.setZones(zoneSet(set));
    if (!set) { showBody.disabled = true; showBody.parentElement.title = "No hay cuerpo base para esta edad"; return; }
    const skip = skipOf();
    Promise.all(["head", "top", "bottom", "shoes"].filter(s => !skip.includes(s)).map(s => c3get(`${pre()}/base/${set}/${s}`).then(parseMeshes).catch(() => []))).then(parts => {
      const list = parts.flat(); if (V3 !== v || my !== baseTok) return;
      if (!list.length) { showBody.disabled = true; showBody.parentElement.title = "No se encontró el juego instalado"; return; }
      v.setBase(list);
    });
  };
  loadBase();
  if (adult && both) {
    $("#vxGender").hidden = false;
    $$("[data-vset]").forEach(b => b.onclick = () => { set = b.dataset.vset; $$("[data-vset]").forEach(x => x.setAttribute("aria-pressed", x === b)); loadBase(); });
  }
  showBody.onchange = () => v.showBase(showBody.checked);
  $$("[data-vskin]").forEach(b => b.onclick = () => { VP.skin = +b.dataset.vskin; saveVP(); v.setSkinColor(SKINS[VP.skin].c); $$("[data-vskin]").forEach(x => x.setAttribute("aria-pressed", x === b)); });

  let lod = 0, channel = "tex", cur = 0, first = true;
  const meshCache = new Map(); let token = 0;
  const loadTex = async (k, my) => {
    try { const img = await c3image(`/${channel}/${it.p}/${k}`); if (my === token && V3 === v) { v.setTexture(img); return img; } }
    catch (e) { if (my === token && V3 === v) { v.setTexture(null); if (channel !== "tex") toast(e.message); } }
    return null;
  };
  const show = async i => {
    const my = ++token, k = sw[i].key; cur = i;
    $$("#vxSw button").forEach((b, j) => { b.classList.toggle("on", j === i); b.setAttribute("aria-pressed", j === i); });
    const nm = sw.length > 1 ? `${colorName(sw[i].color)} · ${i + 1} de ${sw.length}` : "Un solo color";
    $("#vxSwName").textContent = nm;
    msg(first ? "Cargando la malla…" : "");
    try {
      const ck = `${k}|${lod}|${pre()}`;
      let ms = meshCache.get(ck);
      if (!ms) { ms = parseMeshes(await c3get(`${pre()}/mesh/${it.p}/${k}${lod ? "/" + lod.toString(16) : ""}`)); meshCache.set(ck, ms); }
      if (my !== token || V3 !== v) return;
      const s = v.setMeshes(ms, onSkin, !first); first = false; msg("");
      const img = await loadTex(k, my);
      if (my !== token) return;
      showWeight({ ...s, bodyType: info.bodyType, kind: "prenda", texPx: img ? `${img.naturalWidth}×${img.naturalHeight} px` : "" });
    } catch (e) { if (my === token) msg(e.message); }
  };
  const one = sw.length <= 1;
  $("#vxSw").innerHTML = one ? "" : sw.map((s, i) => `<button style="background:${s.color || "#64748B"}" aria-label="${esc(colorName(s.color))}, color ${i + 1} de ${sw.length}" title="${esc(colorName(s.color))}" aria-pressed="false"></button>`).join("");
  $$("#vxSw button").forEach((b, i) => b.onclick = () => show(i));
  $$("[data-vprev],[data-vnext]").forEach(b => { b.disabled = one; b.onclick = () => show((cur + (b.hasAttribute("data-vnext") ? 1 : -1) + sw.length) % sw.length); });
  show(Math.max(0, sw.findIndex(s => s.key === key)));
  // Probador: otras prendas de la biblioteca encima del maniquí.
  const loadTry = async () => {
    const my = ++tryTok; v.clearParts();
    for (const [bt, x] of Object.entries(tryOn)) {
      try {
        const k2 = x.tgi.split(":").join("/");
        const ms = parseMeshes(await c3get(`${pre()}/mesh/${x.p}/${k2}`));
        const img = await c3image(`/tex/${x.p}/${k2}`).catch(() => null);
        if (my !== tryTok || V3 !== v) return;
        v.addPart(ms, img, false, [5, 6, 7, 8].includes(+bt));
      } catch (e) { toast(`No se pudo cargar ${x.short}: ${e.message}`); }
    }
  };
  let tryTok = 0;
  const slots = TRY_SLOTS.filter(([bt]) => bt !== info.bodyType && !(info.bodyType === 5 && (bt === 6 || bt === 7)));
  const ageOk = x => !set || !x.ages || !x.ages.length || x.ages.some(a => AGE_OF_SET[set]?.includes(a));
  // Cada espacio es un buscador (lista desplegable con texto): sirve con miles de prendas.
  const byLabel = {};
  const rows = slots.map(([bt, label, cat]) => {
    const opts = [...D.items.values()].filter(x => x.cat === cat && x.kind !== "obj" && ageOk(x)).sort((a, b) => a.short.localeCompare(b.short, "es"));
    if (!opts.length) return "";
    const map = byLabel[bt] = new Map();
    for (const x of opts) {
      let l = x.creator ? `${x.short} · ${x.creator}` : x.short;
      for (let n = 2; map.has(l); n++) l = `${x.short} · ${x.creator || ""} (${n})`;
      map.set(l, x.id);
    }
    return `<label><span class="muted">${label}</span><input class="input" type="search" list="vxTryL${bt}" data-vtry="${bt}" placeholder="Buscar entre ${opts.length.toLocaleString("es")}" aria-label="${label}: buscar una prenda para combinar"><datalist id="vxTryL${bt}">${[...map.keys()].map(l => `<option value="${esc(l)}"></option>`).join("")}</datalist></label>`;
  }).join("");
  $("#vxTryRows").innerHTML = rows || '<p class="vx-note">No hay otras prendas en tu biblioteca para combinar con esta edad.</p>';
  $$("[data-vtry]").forEach(inp => {
    const pick = () => {
      const bt = +inp.dataset.vtry, id = byLabel[bt]?.get(inp.value.trim());
      if (inp.value.trim() && !id) return; // todavía escribiendo
      if ((inp.dataset.cur || "") === (id || "")) return; // ya estaba elegida
      inp.dataset.cur = id || "";
      if (id) tryOn[bt] = D.items.get(id); else delete tryOn[bt];
      if (id && bt === 5) { delete tryOn[6]; delete tryOn[7]; } else if (id && (bt === 6 || bt === 7)) delete tryOn[5];
      $$("[data-vtry]").forEach(o => { if (!tryOn[+o.dataset.vtry]) { o.value = ""; o.dataset.cur = ""; } });
      loadBase(); loadTry();
    };
    inp.addEventListener("change", pick);
    inp.addEventListener("input", () => { if (byLabel[+inp.dataset.vtry]?.has(inp.value.trim()) || !inp.value) pick(); });
  });
  $$("[data-vpose]").forEach(b => b.onclick = () => {
    VP.pose = b.dataset.vpose; saveVP();
    $$("[data-vpose]").forEach(x => x.setAttribute("aria-pressed", x === b));
    loadBase(); show(cur); loadTry();
  });
  if (!set) $("#vxPoseSec").hidden = true;
  // Niveles de detalle y canales disponibles (modo avanzado).
  c3get(`/lods/${it.p}/${key}`, "json").then(x => {
    if (V3 !== v) return;
    const lods = x.lods && x.lods.length ? x.lods : [0];
    $("#vxLod").innerHTML = lods.map(l => `<button data-vlod="${l}" aria-pressed="${l === lod}">LOD ${l}</button>`).join("");
    $$("[data-vlod]").forEach(b => b.onclick = () => { lod = +b.dataset.vlod; $$("[data-vlod]").forEach(y => y.setAttribute("aria-pressed", y === b)); $("#vxLodNote").textContent = lod === 0 ? "El nivel 0 es el que se ve de cerca en el juego." : "Los niveles más altos se usan cuando el Sim está lejos de la cámara."; show(cur); });
    const ch = { ntex: x.normal, stex: x.specular };
    $$("[data-vch]").forEach(b => {
      if (b.dataset.vch !== "tex") { b.disabled = !ch[b.dataset.vch]; if (b.disabled) b.title = "Esta prenda no trae esa textura"; }
      b.onclick = () => { channel = b.dataset.vch; v.setRaw(channel !== "tex"); $$("[data-vch]").forEach(y => y.setAttribute("aria-pressed", y === b)); loadTex(sw[cur].key, token); };
    });
  }).catch(() => {});
}

/** Cuerpo base según edad y género de la prenda (`yf`, `ym`, `cu`, `pu`, `iu`). */
export function setOfAg(ag) {
  const adult = !!(ag & 0x78);
  return adult ? (ag & 0x1000 && !(ag & 0x2000) ? "ym" : "yf") : ag & 0x04 ? "cu" : ag & 0x02 ? "pu" : ag & 0x80 ? "iu" : null;
}
/** Partes del cuerpo base que tapa cada tipo de prenda. */
const SKIP = { 3: ["head"], 5: ["top", "bottom"], 6: ["top"], 7: ["bottom"], 8: ["shoes"] };
/** Esqueleto del juego para cada cuerpo base (para la pose relajada). */
const RIG_OF = { yf: "au", ym: "au", cu: "cu", pu: "pu", iu: "iu" };
const AGE_OF_SET = { yf: ["Adolescente", "Joven adulto", "Adulto", "Anciano"], ym: ["Adolescente", "Joven adulto", "Adulto", "Anciano"], cu: ["Niño"], pu: ["Niño pequeño"], iu: ["Lactante"] };
const POSES = [["ref", "Brazos abiertos"], ["relax", "Relajada"], ["jarra", "Manos en la cintura"], ["saludo", "Saludando"]];
const TRY_SLOTS = [[2, "Pelo", "Pelo"], [5, "Entero", "Cuerpo entero"], [6, "Arriba", "Partes de arriba"], [7, "Abajo", "Partes de abajo"], [8, "Calzado", "Calzado"]];

/* ------------------------------ Comparar dos prendas ------------------------------ */
let CMP = [];
async function loadCasInto(v, it, el) {
  const key = it.tgi.split(":").join("/");
  let info = {}; try { info = await c3get(`/swatches/${it.p}/${key}`, "json"); } catch {}
  const set = setOfAg(info.ageGender || 0), skip = SKIP[info.bodyType] || [];
  v.setSkinColor(SKINS[VP.skin]?.c || SKINS[2].c); v.setZones(zoneSet(set)); v.setScene(VP.scene); v.setFloor(VP.floor !== false);
  if (set) Promise.all(["head", "top", "bottom", "shoes"].filter(s => !skip.includes(s)).map(s => c3get(`/base/${set}/${s}`).then(parseMeshes).catch(() => []))).then(l => { const list = l.flat(); if (list.length && CMP.includes(v)) v.setBase(list); });
  const ms = parseMeshes(await c3get(`/mesh/${it.p}/${key}`));
  const st = v.setMeshes(ms, [5, 6, 7, 8].includes(info.bodyType));
  try { v.setTexture(await c3image(`/tex/${it.p}/${key}`)); } catch { v.setTexture(null); }
  el.hidden = true;
  return st;
}
async function loadObjInto(v, it, el) {
  const key = it.tgi.split(":").join("/");
  v.setScene(VP.scene); v.setFloor(VP.floor !== false);
  const ms = parseMeshes(await c3get(`/obj/${it.p}/${key}`));
  const imgs = await Promise.all(ms.map((_, i) => c3image(`/otex${i}/${it.p}/${key}/00000000`).catch(() => null)));
  let tris = 0;
  ms.forEach((mm, i) => { tris += v.addPart([mm], imgs[i], false, false, !!imgs[i] && isTranslucent(imgs[i])); });
  v.fit();
  el.hidden = true;
  return { tris, verts: ms.reduce((a, x) => a + x.pos.length / 3, 0) };
}
const isObj = it => it.cat === "Objetos" || it.kind === "obj";
export async function openCompare(a, b) {
  if (isObj(a) !== isObj(b)) { toast("Elegí dos prendas o dos objetos para comparar"); return; }
  CMP.forEach(v => v.dispose()); CMP = [];
  const cell = (it, i) => `<div class="cmp-cell"><div class="cmp-h"><b title="${esc(it.short)}">${esc(it.short)}</b><span class="muted">${esc(it.creator || "")}</span></div><canvas id="cmpC${i}" tabindex="0" aria-label="Vista 3D de ${esc(it.short)}"></canvas><div class="cmp-msg" id="cmpM${i}">Cargando…</div></div>`;
  openModal(`<div class="modal-h"><h2>Comparar en 3D</h2></div><div class="modal-b">
    <p class="muted">Girá o acercá cualquiera de las dos: la otra la sigue, así ves las diferencias desde el mismo ángulo.</p>
    <div class="cmp-grid">${cell(a, 0)}${cell(b, 1)}</div><div class="cmp-foot"><span id="cmpW0"></span><span id="cmpW1"></span></div></div>
    <div class="modal-f"><div style="display:flex;gap:6px"><button class="btn sm" data-cview="0">Frente</button><button class="btn sm" data-cview="1.5708">Costado</button><button class="btn sm" data-cview="3.1416">Atrás</button></div><button class="btn" data-close>Cerrar</button></div>`, { kind: "cmp" });
  const vs = [makeViewer($("#cmpC0")), makeViewer($("#cmpC1"))]; CMP = vs;
  vs[0].onDraw(st => vs[1].setCam(st)); vs[1].onDraw(st => vs[0].setCam(st));
  $$("[data-cview]").forEach(bt => bt.onclick = () => vs[0].view(+bt.dataset.cview));
  const f = n => n.toLocaleString("es");
  const load = isObj(a) ? loadObjInto : loadCasInto;
  const res = await Promise.all([a, b].map((it, i) => load(vs[i], it, $("#cmpM" + i)).catch(e => { const m = $("#cmpM" + i); if (m) m.textContent = e.message; return null; })));
  res.forEach((r, i) => { const el = $("#cmpW" + i); if (el && r) el.textContent = `${f(r.tris)} triángulos · ${f(r.verts)} vértices`; });
  // Misma cámara para los dos: la que deja ver entero al más grande.
  const cams = vs.map(x => x.getCam());
  vs[0].setCam(cams[0].dist >= cams[1].dist ? cams[0] : cams[1]);
  vs[1].setCam(vs[0].getCam());
}

/* ------------------------------ Objetos (Construir y comprar) ------------------------------ */
export async function open3DObject(it) {
  const m = D.merges.get(it.merge);
  const side = `<section class="vx-sec" id="vxStates" hidden><h3>Estado</h3><div id="v3st" class="vx-states" role="group" aria-label="Estado del objeto"></div></section>`;
  const strip = `<div class="swpick obj vx-sw" id="v3sw" role="group" aria-label="Colores"></div><span class="vx-swname" id="vxSwName"></span>`;
  const { msg, v } = openShell({ title: it.short, sub: it.cat, file: m.name, human: false, sideExtra: side, strip });
  if (!v) return;
  let token = 0, first = true, cur = it.tgi, state = "00000000";
  const show = async tgi => {
    const my = ++token, key = tgi.split(":").join("/"); cur = tgi;
    $$("#v3sw button").forEach(b => b.classList.toggle("on", b.dataset.k === tgi));
    msg(first ? "Cargando el modelo…" : "");
    let ms; try { ms = parseMeshes(await c3get(`/obj/${it.p}/${key}`)); } catch (e) { if (my === token) msg(e.message); return; }
    const imgs = await Promise.all(ms.map((_, i) => c3image(`/otex${i}/${it.p}/${key}/${state}`).catch(() => null)));
    if (my !== token || V3 !== v) return;
    v.clearParts(); let tris = 0, glass = 0;
    ms.forEach((mm, i) => { const b = !!imgs[i] && isTranslucent(imgs[i]); glass += b; tris += v.addPart([mm], imgs[i], false, false, b); });
    if (first) { v.fit(); first = false; } msg("");
    const verts = ms.reduce((a, x) => a + x.pos.length / 3, 0), n = $$("#v3sw button").length, idx = $$("#v3sw button").findIndex(b => b.dataset.k === tgi);
    showWeight({ tris, verts, meshes: ms.length, bodyType: -1, kind: "objeto" });
    const noTex = imgs.filter(x => !x).length;
    $("#vxSwName").textContent = [n > 1 ? `Color ${idx + 1} de ${n}` : "Un solo color", glass ? `${glass} parte${glass > 1 ? "s" : ""} translúcida${glass > 1 ? "s" : ""}` : "", noTex ? `${noTex} sin textura` : ""].filter(Boolean).join(" · ");
  };
  show(it.tgi);
  c3get(`/ost/${it.p}/${it.tgi.split(":").join("/")}`, "json").then(list => {
    const el = $("#v3st"); if (!el || list.length < 2) return;
    $("#vxStates").hidden = false;
    const unnamed = x => /^Estado \d+$/.test(x.name), named = list.filter(x => !unnamed(x)), rest = list.filter(unnamed);
    el.innerHTML = named.map(x => `<button class="btn sm${x.state === state ? " primary" : ""}" data-st="${x.state}" aria-pressed="${x.state === state}">${esc(x.name)}</button>`).join("")
      + (rest.length ? `<select class="select" id="v3stx" aria-label="Otros estados"><option value="">Otros estados (${rest.length})</option>${rest.map(x => `<option value="${x.state}">${esc(x.name)}</option>`).join("")}</select>` : "");
    const sx = $("#v3stx");
    const pick = st => { state = st; $$("[data-st]", el).forEach(x => { x.classList.toggle("primary", x.dataset.st === st); x.setAttribute("aria-pressed", x.dataset.st === st); }); if (sx && !rest.some(x => x.state === st)) sx.value = ""; show(cur); };
    $$("[data-st]", el).forEach(b => b.onclick = () => pick(b.dataset.st));
    if (sx) sx.onchange = () => pick(sx.value || "00000000");
  }).catch(() => {});
  try {
    const keys = await c3get(`/osw/${it.p}/${it.tgi.split(":").join("/")}`, "json");
    if (keys.length > 1 && V3 === v) {
      const byKey = new Map(m.items.map(id => D.items.get(id)).filter(Boolean).map(x => [x.tgi, x]));
      $("#v3sw").innerHTML = keys.map((k, i) => {
        const x = byKey.get(k), t = x && x.thumb ? thumbUrl(`${x.p}/${x.thumb}`) : "";
        return `<button data-k="${k}" class="${k === it.tgi ? "on" : ""}" style="${t ? `background-image:url('${t}')` : ""}" aria-label="Color ${i + 1}" title="${esc(x ? x.short : "Color " + (i + 1))}">${t ? "" : i + 1}</button>`;
      }).join("");
      $$("#v3sw button").forEach(b => b.onclick = () => show(b.dataset.k));
      const idx = keys.indexOf(cur); if (idx >= 0) $("#vxSwName").textContent = `Color ${idx + 1} de ${keys.length}`;
    }
  } catch {}
}

/* ------------------------------ Sims del Tray ------------------------------ */
const OUTFIT_CAT = ["Diario", "Formal", "Deportivo", "Para dormir", "Fiesta", "Baño", "Profesión", "Situación", "Especial", "Natación", "Calor", "Frío"];
export async function open3DSim(k, si, outfit) {
  const e = store.TR.entries[k], simName = e.sims[si] || "Sim";
  const side = `<section class="vx-sec" id="vxSimInfo"><h3>Sobre este Sim</h3><p class="vx-note" id="v3info">Buscando las partes del atuendo…</p></section>`;
  const strip = `<span class="muted vx-strip-l">Atuendo</span><div id="v3out" class="vx-outfits" role="group" aria-label="Atuendos"></div>`;
  const { msg, v } = openShell({ title: simName, sub: e.name, human: true, sideExtra: side, strip, stripLabel: "Atuendos" });
  if (!v) return;
  msg("Buscando las partes del atuendo…");
  let o; try { o = await TAURI.core.invoke("sim_outfit", { id: e.id, sim: si, outfit: outfit ?? null }); } catch (err) { msg(String(err)); return; }
  $("#v3out").innerHTML = o.outfits.map((c, i) => `<button class="btn sm ${i === o.outfit ? "primary" : ""}" data-out="${i}" aria-pressed="${i === o.outfit}">${OUTFIT_CAT[c] || "Atuendo " + (i + 1)}</button>`).join("");
  $$("[data-out]").forEach(b => b.onclick = () => open3DSim(k, si, +b.dataset.out));
  v.setZones(zoneSet(o.rig));
  msg(`Cargando ${plural(o.parts.length, "parte", "partes")}…`);
  let skinOk = null;
  const skinP = c3image(`/skin/${e.id}/${si}/${o.outfit}`).then(img => { skinOk = true; if (V3 === v) v.setSkin(img); }).catch(err => { skinOk = err.message; });
  let shown = 0, tris = 0, verts = 0, meshes = 0, fromMods = 0;
  const missing = o.parts.filter(p => p.source === "missing").length;
  await Promise.all(o.parts.filter(p => p.source !== "missing").map(async p => {
    const base = (o.rig ? `/pose/${o.rig}/${o.shape}` : "") + (p.source === "mods" ? `/mesh/${p.p}/${p.key}` : `/gmesh/${p.instance}`);
    const tex = p.source === "mods" ? `/tex/${p.p}/${p.key}` : `/gtex/${p.instance}`;
    let ms; try { ms = parseMeshes(await c3get(base)); } catch { return; }
    let img = null; if (!p.skin) { try { img = await c3image(tex); } catch {} }
    if (V3 !== v) return;
    tris += v.addPart(ms, img, p.skin, [5, 6, 7, 8].includes(p.bodyType));
    verts += ms.reduce((a, x) => a + x.pos.length / 3, 0); meshes += ms.length;
    shown++; if (p.source === "mods") fromMods++; msg("");
  }));
  await skinP; if (V3 !== v) return;
  v.fit(); msg(shown ? "" : "No se encontró ninguna malla para este atuendo.");
  showWeight({ tris, verts, meshes, bodyType: -2, kind: "atuendo" });
  const w = $("#vxWeight"); if (w) w.querySelector("h3").textContent = "Peso del atuendo";
  $("#v3info").textContent = `${plural(shown, "parte", "partes")} (${fromMods} de tu CC)${missing ? `. ${plural(missing, "parte no está", "partes no están")} ni en Mods ni en el juego` : ""}${skinOk === true ? ". Piel con su tono, maquillaje y tatuajes" : `. Piel con color parejo (${skinOk})`}. Forma de cara y cuerpo: ${o.shaped} de ${plural(o.modifiers, "ajuste", "ajustes")}${o.shaped < o.modifiers ? " (el resto todavía no se aplica)" : ""}.`;
}
