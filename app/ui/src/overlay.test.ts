import { expect, test } from "vitest";
import type { Drop, OverlayView } from "./api";
import { morph } from "./dom";
import { drop as piece } from "./fake";
import { flash, type Look, overlayHtml, panelHtml } from "./overlay-view";

const drop = (t: number, name: string, chaos: number | null = 2): Drop => piece(name, 2, chaos, { t });
const view: OverlayView = {
  inMap: true, mapName: "Dunes", rune: null, seconds: 61, ticking: true, paused: false, chaos: 45.4, divine: 368, cost: 5.4, tally: null, maps: 8,
  recent: [drop(9_000, "Chaos Orb"), drop(5_000, "Vaal Orb"), drop(1_000, "Exalted Orb")], items: 3,
  split: [{ category: "currency", chaos: 45.4 }], valuable: [drop(8_000, "Divine Orb", 368)],
  session: { seconds: 3600, chaos: 736, perHour: 736, cost: null, tally: null, average: { chaos: 92, seconds: 450 }, items: 70, completed: 7 },
};
const look: Look = { mode: "compact", scale: 1, parts: { session: true, progress: true, loot: true, drops: true, tally: true, feed: true }, valuableOnly: false, moving: false };
const show = (v: OverlayView | null, now: number, late = 0, more: Partial<Look> = {}) => {
  const el = document.createElement("div");
  el.innerHTML = overlayHtml(v, now, late, { ...look, ...more });
  return el;
};

const showPanel = (v: OverlayView | null, late = 0, more: Partial<Look> = {}) => {
  const el = document.createElement("div");
  el.innerHTML = panelHtml(v, late, { ...look, mode: "expanded", ...more });
  return el;
};

test("in a map: its time, number, value and the last pickups", () => {
  const el = show(view, 10_000, 3);
  expect(el.querySelector(".t")!.textContent).toBe("1:04Map 8, session 1:00:03");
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
  expect(el.querySelector(".t")!.textContent).toBe("1 mapin 1:00:00");
  expect(el.querySelector(".v")!.textContent).toContain("2.0");
});

test("a paused session says so", () => {
  const el = show({ ...view, inMap: false, mapName: null, ticking: false, paused: true }, 10_000, 3);
  expect(el.querySelector(".t")!.textContent).toBe("Paused8 maps in 1:00:00");
});

test("while it is moved there is always something to drag", () => {
  expect(show(null, 0).textContent).toBe("");
  const el = show(null, 0, 0, { moving: true });
  expect(el.textContent).toContain("Drag me, then press Done");
  expect(el.querySelector(".ov")).not.toBeNull();
});

test("loot without any price says so instead of 0", () => {
  const el = show({ ...view, chaos: null, divine: null, recent: [drop(9_000, "Chaos Orb", null)] }, 10_000);
  expect(el.querySelector(".sum")!.textContent).toBe("No price");
});

test("expanded: the session, this map against the average, its loot and the last valuable drops", () => {
  const el = showPanel(view, 3);
  expect(el.querySelector(".nums")!.textContent).toBe("Session1:00:03Value2.0 divPer hour2.0 divPer map92 cItems70");
  expect([...el.querySelectorAll(".track i")].map((i) => i.getAttribute("style"))).toEqual(["width:24.7%", "width:7.1%"]);
  expect(el.querySelector(".cats")!.textContent).toBe("Currency 45 c");
  expect(el.querySelector(".dear")!.textContent).toContain("Divine Orb");
});

test("expanded: hidden parts are gone, and with all of them the panel", () => {
  const parts = { session: false, progress: false, loot: false, drops: true, tally: false, feed: false };
  expect(showPanel(view, 0, { parts }).querySelectorAll(".panel > div").length).toBe(1);
  expect(show(view, 10_000, 0, { mode: "expanded", parts }).querySelector(".feed")).toBeNull();
  expect(showPanel(view, 0, { parts: { ...parts, drops: false } }).querySelector(".panel")).toBeNull();
});

test("expanded on the first map: no average yet, and no hourly value before 10 minutes", () => {
  const el = showPanel({ ...view, session: { ...view.session, average: null, perHour: null } });
  expect(el.querySelector(".prog")).toBeNull();
  expect(el.querySelector(".nums")!.textContent).toContain("after 10 min");
});

test("only valuable pickups, if so chosen", () => {
  const names = [...show(view, 10_000, 0, { valuableOnly: true }).querySelectorAll(".feed div")].map((d) => d.textContent);
  expect(names.length).toBe(1);
  expect(names[0]).toContain("Divine Orb");
});

test("two of the same item in one moment are two lines", () => {
  const lines = show({ ...view, recent: [drop(9_000, "Chaos Orb"), drop(9_000, "Chaos Orb")] }, 10_000).querySelectorAll(".feed div");
  expect(new Set([...lines].map((d) => d.getAttribute("data-k"))).size).toBe(2);
});

test("expanded: past maps without any price have no average value", () => {
  const el = showPanel({ ...view, session: { ...view.session, average: { chaos: null, seconds: 450 } } });
  expect(el.textContent).not.toMatch(/-0|average 0 c|average No price/);
  expect(el.textContent).toContain("average 7:30");
});

test("a pickup flashes the overlay, whose layout knows nothing of it", () => {
  const root = document.createElement("div");
  const draw = () => morph(root, overlayHtml(view, 10_000, 0, look));
  draw();
  const before = root.innerHTML;
  flash(root, true);
  expect(root.innerHTML, "nothing inside changes").toBe(before);
  const marks = [...root.classList];
  expect(marks).toHaveLength(2);
  draw();
  expect([...root.classList], "the next drawing does not cut it short").toEqual(marks);
  // Only together, and only to animate: once such a mark was also the name of a list, and the band was laid out like one.
  const all = show(view, 10_000, 0, { mode: "expanded" });
  for (const m of marks) expect(all.querySelector(`.${m}`), m).toBeNull();
  flash(root, false);
  expect(root.classList).toHaveLength(1);
});

test("the band shows the painting of the map, between maps none", () => {
  expect(show(view, 10_000).querySelector<HTMLImageElement>(".med img")!.src).toContain("/card/Acclimatisation");
  expect(show({ ...view, inMap: false, mapName: null }, 10_000).querySelector(".med img")).toBeNull();
});

test("expanded: the profit takes the place of the items once the cost is known", () => {
  const nums = (cost: number) => showPanel({ ...view, session: { ...view.session, cost } }).querySelector(".nums")!;
  expect(nums(368).textContent).toMatch(/Profit\+1\.0 div$/);
  expect(nums(1104).querySelector(".down")!.textContent).toBe("\u22121.0 div");
  expect(show(view, 10_000, 0, { mode: "expanded" }).textContent).toContain("cost 5.4 c");
});

test("gold and kills hang under the band in both modes, unless they are switched off", () => {
  const counted = { ...view, tally: { kills: [1200, 30, 4, 1] as [number, number, number, number], gold: 2500 } };
  for (const mode of ["compact", "expanded"] as const) {
    expect(show(counted, 10_000, 0, { mode }).querySelector(".panel .cats")!.textContent).toBe("Gold 2,500Killed 1,235");
  }
  expect(show(counted, 10_000).querySelectorAll(".panel > div"), "nothing else in the compact one").toHaveLength(1);
  expect(show(counted, 10_000, 0, { parts: { ...look.parts, tally: false } }).querySelector(".panel")).toBeNull();
  expect(show(view, 10_000).querySelector(".panel"), "an older mod does not count").toBeNull();
});

test("the panel is a window of its own: the band never grows with it", () => {
  expect(show(view, 10_000, 0, { mode: "expanded" }).querySelector(".panel"), "not under the band").toBeNull();
  expect(showPanel(view).querySelector(".ov, .feed, .move"), "nothing of the band").toBeNull();
  expect(showPanel({ ...view, tally: { kills: [1, 0, 0, 0], gold: 5 } }).textContent, "gold and kills stay with the band").not.toContain("Gold");
  expect(showPanel(view, 0, { mode: "compact" }).textContent).toBe("");
});

test("the panel can be dragged before there is anything to show", () => {
  expect(showPanel(null).textContent).toBe("");
  expect(showPanel(null, 0, { moving: true }).querySelector(".nums")).not.toBeNull();
});
