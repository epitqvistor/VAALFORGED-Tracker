import { expect, test } from "vitest";
import type { Drop, OverlayView } from "./api";
import { overlayHtml } from "./overlay-view";

const drop = (t: number, name: string, chaos: number | null = 2): Drop => ({ t, at: 0, base: name, name, icon: null, count: 2, chaos });
const view: OverlayView = {
  inMap: true, mapName: "Dunes", rune: null, seconds: 61, ticking: true, chaos: 45.4, divine: 368, maps: 8,
  recent: [drop(9_000, "Chaos Orb"), drop(5_000, "Vaal Orb"), drop(1_000, "Exalted Orb")],
};
const show = (v: OverlayView | null, now: number, late = 0, moving = false) => {
  const el = document.createElement("div");
  el.innerHTML = overlayHtml(v, now, late, moving);
  return el;
};

test("in a map: its time, number, value and the last pickups", () => {
  const el = show(view, 10_000, 3);
  expect(el.querySelector(".t")!.textContent).toMatch(/1:04\s*Map 8/);
  expect(el.querySelector(".v")!.textContent).toContain("45");
  expect([...el.querySelectorAll(".feed div")].map((d) => d.textContent!.trim())[0]).toMatch(/2 × Chaos Orb\s+2\.0 c/);
});

test("each pickup is gone 8 seconds after it came", () => {
  expect(show(view, 10_000).querySelectorAll(".feed div").length).toBe(2);
  expect(show(view, 12_500).querySelectorAll(".feed div").length).toBe(2);
  expect(show(view, 14_000).querySelectorAll(".feed div").length).toBe(1);
  expect(show(view, 17_000).querySelectorAll(".feed div").length).toBe(0);
});

test("the clock stands while the map is quiet", () => {
  expect(show({ ...view, ticking: false }, 10_000, 3).querySelector(".t")!.textContent).toContain("1:01");
});

test("in a hideout: maps so far and the session's value", () => {
  const el = show({ ...view, inMap: false, mapName: null, chaos: 736, maps: 1 }, 10_000);
  expect(el.querySelector(".t")!.textContent!.trim()).toBe("1 map");
  expect(el.querySelector(".v")!.textContent).toContain("2.0");
});

test("while it is moved there is always something to drag", () => {
  expect(show(null, 0).textContent).toBe("");
  const el = show(null, 0, 0, true);
  expect(el.textContent).toContain("Drag me, then press Done");
  expect(el.querySelector(".ov")).not.toBeNull();
});

test("loot without any price says so instead of 0", () => {
  const el = show({ ...view, chaos: null, divine: null, recent: [drop(9_000, "Chaos Orb", null)] }, 10_000);
  expect(el.querySelector(".v")!.textContent).toBe("No price");
});
