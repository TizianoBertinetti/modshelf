// Secuencia de deshacer de la interfaz. Correr desde la raíz: node --test tests/ui/history.test.mjs
import test from "node:test";
import assert from "node:assert/strict";
import { createHistory, pendingTop } from "../../ui/js/history.js";

function setup({ undo, entries, gameOpen = false, check = { previousSession: false, changed: 0 } }) {
  const log = [], shown = [], asked = [];
  let list = entries;
  const h = createHistory({
    invoke: async (cmd, args) => {
      if (cmd === "history_list") return list;
      if (cmd === "history_check") return check;
      if (cmd === "history_undo") {
        const r = await undo(args.id);
        list = list.map(e => (e.id === args.id ? { ...e, undone: true } : e));
        return r;
      }
      if (cmd === "history_discard") { list = list.filter(e => e.id !== args.id); return null; }
      throw new Error("comando inesperado: " + cmd);
    },
    blocked: () => gameOpen,
    toast: m => log.push(m),
    showLibrary: l => shown.push(l),
    confirm: (e, c) => asked.push([e.id, c]),
  });
  return { h, log, shown, asked, add: e => { list = [e, ...list]; } };
}

const entry = (id, undone = false) => ({ id, label: `cambio ${id}`, undone });

test("toca deshacer el más nuevo sin deshacer", () => {
  assert.equal(pendingTop([entry(3, true), entry(2), entry(1)]).id, 2);
  assert.equal(pendingTop([entry(1, true)]), null);
});

test("no anuncia «Deshecho» hasta que el backend confirma", async () => {
  let finish;
  const { h, log, shown } = setup({ entries: [entry(1)], undo: () => new Promise(r => { finish = r; }) });
  await h.refresh();
  const running = h.undo();
  await new Promise(r => setImmediate(r));
  assert.deepEqual(log, []);
  assert.equal(h.busy, true);
  assert.equal(await h.undo(), false, "un segundo Ctrl+Z mientras tanto no hace nada");
  finish({ library: "lib", skipped: 0 });
  assert.equal(await running, true);
  assert.deepEqual(log, ["Deshecho: cambio 1"]);
  assert.deepEqual(shown, ["lib"]);
  assert.equal(pendingTop(h.entries), null);
});

test("si falla, lo informa y el cambio se conserva para reintentar", async () => {
  let fails = true;
  const { h, log, shown } = setup({
    entries: [entry(2), entry(1)],
    undo: async () => { if (fails) throw "falta la copia"; return { library: "lib", skipped: 0 }; },
  });
  await h.refresh();
  assert.equal(await h.undo(), false);
  assert.match(log[0], /No se pudo deshacer: falta la copia/);
  assert.equal(log.some(m => m.startsWith("Deshecho")), false);
  assert.equal(pendingTop(h.entries).id, 2);
  assert.equal(h.failedId, 2);
  assert.deepEqual(shown, []);

  fails = false;
  assert.equal(await h.undo(), true);
  assert.equal(h.failedId, null);
  assert.equal(pendingTop(h.entries).id, 1);
});

test("con el juego abierto no llama al backend", async () => {
  let calls = 0;
  const { h, log } = setup({ entries: [entry(1)], gameOpen: true, undo: async () => { calls++; return {}; } });
  await h.refresh();
  assert.equal(await h.undo(), false);
  assert.equal(calls, 0);
  assert.deepEqual(log, []);
  assert.equal(pendingTop(h.entries).id, 1);
});

test("pide confirmación si es de otra sesión o cambiaron los archivos, y no toca nada sin ella", async () => {
  for (const check of [{ previousSession: true, changed: 0 }, { previousSession: false, changed: 2 }]) {
    let undone = 0;
    const { h, asked } = setup({ entries: [entry(1)], check, undo: async () => { undone++; return { library: "lib", skipped: 0 }; } });
    await h.refresh();
    assert.equal(await h.undo(), false);
    assert.equal(undone, 0);
    assert.deepEqual(asked, [[1, check]]);
    assert.equal(h.busy, false);
    assert.equal(await h.undo(1), true);
    assert.equal(undone, 1);
  }
});

test("recorded() avisa si el cambio no quedó anotado", async () => {
  const { h, log, add } = setup({ entries: [entry(1)], undo: async () => ({}) });
  await h.refresh();
  add(entry(2));
  assert.equal(await h.recorded(), true);
  assert.deepEqual(log, []);
  assert.equal(await h.recorded(), false);
  assert.match(log[0], /no se pudo anotar/);
});

test("quitar de la lista destraba los cambios anteriores", async () => {
  const { h } = setup({ entries: [entry(2), entry(1)], undo: async () => ({}) });
  await h.refresh();
  await h.discard(2);
  assert.equal(pendingTop(h.entries).id, 1);
});
