// Visita guiada. Correr desde la raíz: node --test tests/ui/tour.test.mjs
import test from "node:test";
import assert from "node:assert/strict";
import { STEPS, TOUR, around, cardPlace, follow, nextStep } from "../../ui/js/tour.js";

const still = { view: "home", active: null, top: 7, topBefore: 7 };

test("avanza con lo que hace la persona", () => {
  for (const step of ["start", "library", "pick", "off", "review", "reviewed", "install", "end"]) assert.equal(follow(step, still), step);
  assert.equal(follow("library", { ...still, view: "explorer" }), "pick");
  assert.equal(follow("pick", { ...still, active: "i1" }), "off");
  assert.equal(follow("off", { ...still, top: 8 }), "undo");
  assert.equal(follow("undo", { ...still, top: 8 }), "undo");
  assert.equal(follow("undo", still), "review");
  assert.equal(follow("review", { ...still, view: "conflicts" }), "reviewed");
  assert.equal(follow("install", { ...still, view: "catalog" }), "end");
});

test("el primer cambio de todos también se deshace", () => {
  const none = { ...still, top: null, topBefore: null };
  assert.equal(follow("off", none), "off");
  assert.equal(follow("off", { ...none, top: 1 }), "undo");
  assert.equal(follow("undo", none), "review");
});

test("se puede saltar hasta el final, también con la carpeta vacía", () => {
  for (const items of [0, 12]) {
    let step = "start", n = 0;
    while (step && n < 20) { step = nextStep(step, items); n++; }
    assert.equal(step, null);
  }
  assert.equal(nextStep("start", 0), "review");
  assert.equal(Math.max(...Object.values(TOUR).map(s => s.number || 0)), STEPS);
});

test("la tarjeta no tapa lo que señala ni se sale", () => {
  const view = { w: 1180, h: 760 }, card = { w: 360, h: 220 };
  for (const hole of [{ x: 8, y: 120, w: 210, h: 38 }, { x: 1000, y: 10, w: 44, h: 44 }, { x: 860, y: 500, w: 300, h: 40 }, { x: 200, y: 10, w: 800, h: 40 }, { x: 200, y: 700, w: 800, h: 40 }]) {
    const { x, y } = cardPlace(hole, card, view);
    assert.ok(x >= 0 && y >= 0 && x + card.w <= view.w && y + card.h <= view.h);
    assert.ok(x + card.w <= hole.x || x >= hole.x + hole.w || y + card.h <= hole.y || y >= hole.y + hole.h);
    const area = around(hole, view).reduce((a, r) => a + r.w * r.h, 0);
    assert.equal(area + hole.w * hole.h, view.w * view.h);
  }
});
