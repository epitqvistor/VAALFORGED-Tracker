import { expect, test } from "vitest";
import { columns, growth, niceTicks, pinsOf, thin, ticks, timeline } from "./charts";
import { drop, map } from "./fake";

test("a pickup lifts the line at its moment, over all maps in one row", () => {
  const g = growth([map(1, 100, [drop("a", 1, 10, { at: 50 })]), map(2, 60, [drop("b", 1, null), drop("c", 1, 5, { at: 70 })])]);
  expect(g.points).toEqual([{ x: 50, y: 10 }, { x: 160, y: 15 }]);
  expect([g.length, g.borders]).toEqual([160, [100]]);
});

test("a map of no length yet does not divide by zero", () => {
  const html = timeline({ points: [{ x: 0, y: 10 }], length: 0, divine: null, height: "1rem", label: "v" });
  expect(html).not.toMatch(/NaN|Infinity/);
  expect(timeline({ points: [], length: 100, divine: null, height: "1rem", label: "v" })).toContain("M0 100H1000");
});

test("thinning keeps the last point and rises all the same", () => {
  const all = Array.from({ length: 5000 }, (_, i) => ({ x: i, y: i * 2 }));
  const few = thin(all, 320);
  expect(few.length).toBe(320);
  expect(few.at(-1)).toEqual(all.at(-1));
  expect(few.every((p, i) => !i || p.y > few[i - 1]!.y)).toBe(true);
});

test("pictures: none below the limit, and of two that would cover each other the dearer one", () => {
  const pins = pinsOf([map(1, 100, [drop("cheap", 1, 4, { at: 10 }), drop("x", 1, 30, { at: 10 }), drop("y", 1, 200, { at: 40 }), drop("z", 1, 30, { at: 40.5 })])], 5);
  expect(pins.map((p) => p.drop.name)).toEqual(["x", "y"]);
});

test("round steps, in the unit the values are written in", () => {
  expect(niceTicks(240, null)).toEqual([0, 100, 200]);
  expect(niceTicks(1000, 100)).toEqual([0, 500, 1000]);
  expect(niceTicks(0, 100)).toEqual([0]);
  expect(niceTicks(75_000, 1).length).toBeLessThan(6);
});

test("time marks stay readable", () => {
  expect(ticks(250)).toEqual([60, 120, 180]);
  for (const s of [60, 900, 5400, 20_000, 90_000]) expect(ticks(s).length).toBeLessThanOrEqual(8);
});

test("a column says what it is and can be pressed", () => {
  const html = columns({ items: [{ key: 7, v: 5, tip: "Dunes\n5 c", action: "map" }], divine: null, height: "1rem", label: "v" });
  expect(html).toContain('data-k="7"');
  expect(html).toContain('aria-label="Dunes, 5 c"');
});
