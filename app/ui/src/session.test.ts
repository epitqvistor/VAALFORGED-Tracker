import { expect, test } from "vitest";
import session from "../../../fixtures/views/session.json";
import type { Drop, SessionView } from "./api";
import { dearest, merged, renderSession, startedText, unpricedText } from "./session";

const view = session as unknown as SessionView;
const drop = (name: string, count: number, chaos: number | null): Drop => ({ t: 0, at: 0, base: name, name, icon: null, count, chaos });

test("the same items are one tile, dearest first", () => {
  const tiles = merged([drop("Chaos Orb", 2, 2), drop("Divine Orb", 1, 368), drop("Chaos Orb", 3, 3), drop("Ring", 1, null)]);
  expect(tiles.map((d) => [d.name, d.count, d.chaos])).toEqual([["Divine Orb", 1, 368], ["Chaos Orb", 5, 5], ["Ring", 1, null]]);
});

test("items without a price are told in words", () => {
  expect(unpricedText({ uniques: 2, rares: 1, other: 0 })).toBe("2 uniques and 1 rare");
  expect(unpricedText({ uniques: 1, rares: 2, other: 3 })).toBe("1 unique, 2 rares and 3 other items");
  expect(unpricedText({ uniques: 0, rares: 0, other: 1 })).toBe("1 other item");
  expect(unpricedText({ uniques: 0, rares: 0, other: 0 })).toBe("");
});

test("when a session began reads as a sentence", () => {
  const at = (day: number, hour: number) => new Date(2026, 11, day, hour, 5).getTime();
  const now = at(17, 21);
  expect([at(17, 18), at(16, 18), at(15, 18)].map((t) => startedText(t, now))).toEqual([
    "Started at 18:05",
    "Started yesterday, 18:05",
    "Started Tuesday, 18:05",
  ]);
});

test("a whole session draws every map and marks the chosen one", () => {
  const el = document.createElement("div");
  const chosen = dearest(view)!;
  renderSession(el, view, chosen);
  expect(el.querySelectorAll(".node").length).toBe(view.maps.length);
  expect(el.querySelector(".node[aria-pressed=true]")?.getAttribute("data-k")).toBe(String(chosen));
  expect(el.querySelector(".det h2")?.textContent).toBe(view.maps.find((m) => m.id === chosen)!.name);
  expect(el.innerHTML).not.toMatch(/undefined|NaN|null/);
});

test("a session without maps still draws", () => {
  const el = document.createElement("div");
  renderSession(el, { ...view, maps: [], best: null, seconds: 0, chaos: 0, perHour: null }, 0);
  expect(el.textContent).toContain("Enter a map");
  expect(el.innerHTML).not.toMatch(/undefined|NaN/);
});

test("loot without any price says so instead of 0", () => {
  const el = document.createElement("div");
  const map = { ...view.maps[0]!, chaos: null, drops: [drop("Chaos Orb", 5, null)] };
  renderSession(el, { ...view, maps: [map], best: null, chaos: null, divine: null, perHour: null }, map.id);
  expect(el.querySelector(".total")!.textContent).toBe("No price");
  expect(el.querySelector(".node .worth")!.textContent).toContain("No price");
  expect(el.querySelector(".sub")!.textContent).toContain("No price");
  expect(el.querySelector(".plot"), "nothing to draw").toBeNull();
  expect(el.textContent).not.toMatch(/\b0 c\b|Hourly value|null/);
});
