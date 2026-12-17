import { expect, test } from "vitest";
import type { Drop, MapView } from "./api";
import { plotPath, ticks } from "./plot";

const drop = (at: number, chaos: number | null): Drop => ({ t: 0, at, base: "b", name: "n", icon: null, count: 1, chaos });
const map = (seconds: number, drops: Drop[]): MapView => ({
  id: 1, name: "Dunes", rune: null, seconds, live: false, completed: true,
  chaos: drops.reduce((sum, d) => sum + (d.chaos ?? 0), 0), drops, unpriced: { uniques: 0, rares: 0, other: 0 },
});

test("an empty map has no pins and a flat line", () => {
  expect(plotPath(map(100, []), 700, 100)).toEqual({ path: "M0 100L700 100", pins: [] });
});

test("a drop steps up at its time", () => {
  const { path } = plotPath(map(100, [drop(50, 10), drop(75, 10)]), 1000, 100, 20);
  expect(path).toBe("M0 100L500 100L500 60L750 60L750 20L1000 20");
});

test("pins only from 5 c", () => {
  const { pins } = plotPath(map(100, [drop(10, 4.9), drop(20, 5), drop(30, 25), drop(40, 120)]), 1000, 100);
  expect(pins.map((p) => [p.x, p.size])).toEqual([[200, 36], [300, 44], [400, 58]]);
});

test("of pictures that would cover each other only the dearest stays", () => {
  const { pins } = plotPath(map(100, [drop(10, 30), drop(40, 200), drop(40.5, 30), drop(90, 6)]), 1000, 100);
  expect(pins.map((p) => p.drop.chaos)).toEqual([30, 200, 6]);
});

test("items without a price leave the line flat", () => {
  expect(plotPath(map(100, [drop(50, null)]), 700, 100)).toEqual({ path: "M0 100L700 100", pins: [] });
});

test("a map of no length yet does not divide by zero", () => {
  const { path } = plotPath(map(0, [drop(0, 10)]), 700, 100);
  expect(path).not.toContain("NaN");
});

test("time marks stay readable", () => {
  expect(ticks(700)).toEqual([120, 240, 360, 480, 600]);
  expect(ticks(250)).toEqual([120]);
  expect(ticks(5400).length).toBeLessThanOrEqual(8);
});
