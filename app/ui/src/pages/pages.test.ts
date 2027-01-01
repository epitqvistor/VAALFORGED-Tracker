import { beforeEach, expect, test } from "vitest";
import history from "../../../../fixtures/views/history.json";
import loot from "../../../../fixtures/views/loot.json";
import runs from "../../../../fixtures/views/runs.json";
import stash from "../../../../fixtures/views/stash.json";
import type { Category, HistoryRow, LootView, RunView, SessionView, StashRow, StashView } from "../api";
import { drop, fakeApp, map, settings, shown, view } from "../fake";
import { badge, painting, watchMissingPictures } from "../dom";
import type { Page } from "../page";
import { PAINTINGS } from "../paintings";
import { economyPage, sure } from "./economy";
import { comparison, historyPage } from "./history";
import { lootPage } from "./loot";
import { kinds, mapsPage } from "./maps";
import { overviewPage } from "./overview";
import { SessionDetail, sessionPage } from "./session";
import { changed, settingsPage } from "./settings";
import { everything, stashPage } from "./stash";

const rows = history as unknown as HistoryRow[];
const allRuns = runs as unknown as RunView[];
const allLoot = loot as unknown as LootView;
const stashes = stash as unknown as StashView[];
const HOUR = 3_600_000;
const answers = {
  get_history: rows, get_runs: allRuns, get_loot: allLoot, get_finds: [], get_stash: stashes, get_session: { ...view, running: false },
  get_prices: { league: "Allflame", hour: 10 * HOUR, divine: [[8 * HOUR, 360], [9 * HOUR, 364], [10 * HOUR, 369]], leagues: ["Allflame"] },
  get_storage: { dir: "D:/data", size: 350_000, sessions: 2, maps: 3, pickups: 12 },
};
const PAGES = [overviewPage, sessionPage, mapsPage, lootPage, stashPage, economyPage, historyPage];
const clean = (el: HTMLElement) => expect(el.innerHTML).not.toMatch(/undefined|NaN|Infinity|\[object|>null/);

let ctx: ReturnType<typeof fakeApp>;
beforeEach(() => void (ctx = fakeApp(answers, { session: { ...view, running: true } })));

const open = async (p: Page) => {
  await p.load?.();
  shown(() => p.html());
  return p;
};
const click = async (p: Page, selector: string) => {
  const b = document.querySelector<HTMLElement>(selector)!;
  expect(b, selector).not.toBeNull();
  await p.act!(b.dataset.do!, b);
  shown(() => p.html());
};
const type = (p: Page, id: string, value: string) => {
  const c = document.querySelector<HTMLInputElement>(`[data-in="${id}"]`)!;
  c.value = value;
  p.input!(c);
  shown(() => p.html());
};
const texts = (selector: string) => [...document.querySelectorAll(selector)].map((el) => el.textContent!.replace(/\s+/g, " ").trim());

test("every page draws from what the program sends", async () => {
  for (const make of PAGES) {
    await open(make(ctx.app));
    clean(document.body);
    expect(document.querySelector("h1, h2"), make.name).not.toBeNull();
  }
});

test("every page has something to say when there is nothing", async () => {
  const nothing = { rows: [], divine: null, market: 0, older: 0, unpriced: 0, untraded: 0, seconds: 0, maps: 0 };
  const none = fakeApp({ get_history: [], get_runs: [], get_loot: nothing, get_stash: [], get_prices: null });
  for (const make of PAGES) {
    await open(make(none.app));
    clean(document.body);
    expect(document.querySelector(".empty p")?.textContent, make.name).toBeTruthy();
  }
});

test("without a running session the overview shows the last one and says so", async () => {
  await open(overviewPage(fakeApp(answers, { lastSaved: rows[0]! }).app));
  expect(document.querySelector(".state")!.textContent).toContain("Last session");
  expect(document.querySelector('[data-do="start"]')).not.toBeNull();
});

test("a reset asks first, and then nothing is left", async () => {
  const f = fakeApp(answers, { lastSaved: rows[0]! });
  const p = await open(overviewPage(f.app));
  const asked = () => f.calls.filter(([name]) => name === "reset_statistics").length;
  await click(p, '[data-do="reset"]');
  expect(document.querySelector(".ask")!.textContent).toMatch(/^Reset all statistics\?/);
  await click(p, '[data-do="keep"]');
  expect([document.querySelector(".ask"), asked()]).toEqual([null, 0]);
  await click(p, '[data-do="reset"]');
  f.app.state.lastSaved = null;
  await click(p, '[data-do="reset-now"]');
  expect(asked()).toBe(1);
  expect(document.querySelector(".empty h2")!.textContent).toBe("The ledger is empty");
});

test("a session without a map yet speaks of the last one, not of zeros", async () => {
  await open(overviewPage(fakeApp(answers, { session: { ...view, running: true, maps: [] } }).app));
  expect(document.querySelector(".strip")).toBeNull();
  expect(document.querySelector(".empty")!.textContent).toMatch(/Waiting for a map.*Your last session made .+ in \d+ maps?\./);
});

test("a session: all maps, one map, and only what was searched for", async () => {
  const s: SessionView = {
    ...view, chaos: 45, divine: null,
    maps: [map(1, 60, [drop("Chaos Orb", 5, 5), drop("Vaal Orb", 1, 40)]), map(2, 60, [drop("Ring", 1, null, { category: "rare", rarity: "rare", worth: "untraded" })], { name: "Mesa" })],
  };
  const p = await open(sessionPage(fakeApp({}, { session: s }).app));
  const names = () => texts("tbody .item b");
  expect(document.querySelectorAll(".maps .map").length).toBe(3);
  expect(names()).toEqual(["Vaal Orb", "Chaos Orb", "Ring"]);
  expect(texts("tbody tr.dear .item b")).toEqual(["Vaal Orb"]);
  await click(p, '.map[data-id="2"]');
  expect(names()).toEqual(["Ring"]);
  expect(document.querySelector(".dethead")!.textContent).toContain("No price");
  await click(p, ".map.all");
  await click(p, '[data-do="cat"][data-id="currency"]');
  expect(names().length).toBe(2);
  type(p, "query", "chaos");
  expect(names()).toEqual(["Chaos Orb"]);
  type(p, "query", "nothing like it");
  expect(texts(".nothing")).toEqual(["Nothing matches."]);
});

test("the same items are one line, and every pickup its own when asked for", () => {
  const detail = new SessionDetail(ctx.app);
  const s = { ...view, maps: [map(1, 60, [drop("Chaos Orb", 15, 15), drop("Chaos Orb", 12, 12)])] };
  const draw = () => shown(() => detail.html(s));
  const check = (id: string, checked: boolean) => {
    const box = Object.assign(document.createElement("input"), { type: "checkbox", checked });
    box.dataset.in = id;
    detail.input(box);
    draw();
  };
  draw();
  expect(texts("tbody tr").length).toBe(1);
  expect(texts("tbody td.num")).toEqual(expect.arrayContaining(["27", "27 c"]));
  expect(texts("thead th").at(-1)).toBe("Last found");
  check("valuable", true);
  expect(texts("tbody tr").length, "27 c together").toBe(1);
  check("single", true);
  expect(texts("tbody tr").length, "neither is worth 20 c").toBe(0);
  check("valuable", false);
  expect(texts("tbody tr").length).toBe(2);
});

test("ending a session is asked about first, unless it is empty", async () => {
  const p = await open(sessionPage(ctx.app));
  await click(p, '[data-do="ask-end"]');
  expect(ctx.calls).toEqual([]);
  expect(document.body.textContent).toContain("End and save this session?");
  expect(p.escape!()).toBe(true);
  expect(p.escape!()).toBe(false);
  const empty = fakeApp({}, { session: { ...view, maps: [] } });
  await click(await open(sessionPage(empty.app)), '[data-do="ask-end"]');
  expect(empty.calls).toEqual([["end_session", undefined]]);
});

test("a session is paused and goes on from both pages, and says that it is paused", async () => {
  for (const make of [overviewPage, sessionPage]) {
    const on = fakeApp(answers, { session: { ...view, running: true } });
    await open(make(on.app));
    expect(document.body.textContent).not.toContain("Paused");
    expect(document.querySelector('[data-do="pause"]')).not.toBeNull();
    const off = fakeApp(answers, { session: { ...view, running: true, paused: true } });
    await open(make(off.app));
    expect(document.body.textContent).toContain("Paused");
    expect(document.querySelector('[data-do="pause"]')).toBeNull();
    expect(document.querySelector('[data-do="resume"]')).not.toBeNull();
  }
});

test("runs of one map are put together, the unpriced not as 0", () => {
  const run = (id: number, name: string, seconds: number, chaos: number | null) => ({ ...allRuns[0]!, id, name, seconds, chaos, completed: true });
  const [dunes, mesa] = kinds([run(1, "Dunes", 400, 10), run(2, "Mesa", 100, null), run(3, "Dunes", 500, 20)]);
  expect([dunes!.runs.length, dunes!.each, dunes!.best, dunes!.perHour]).toEqual([2, 15, 20, 120]);
  expect([mesa!.each, mesa!.perHour, mesa!.best]).toEqual([null, null, null]);
});

test("maps: the richest lies open, a search narrows, closing stays closed", async () => {
  const p = await open(mapsPage(ctx.app));
  expect(document.querySelector(".sidepane h2")).not.toBeNull();
  await click(p, '[data-do="unpick"]');
  await open(p);
  expect(document.querySelector(".sidepane")).toBeNull();
  type(p, "query", "no such map");
  expect(document.body.textContent).toContain("No map has that name.");
});

test("the chosen map shows its painting; a map without one, or a game without it, does not", async () => {
  const p = await open(mapsPage(ctx.app));
  const name = document.querySelector(".sidepane h2")!.textContent!;
  const art = document.querySelector<HTMLImageElement>(".sidepane .mapart");
  expect(art?.src.split("?")[0]).toBe(`http://art.localhost/card/${PAINTINGS[name]}`);
  expect(painting("Nowhere")).toBe("");
  watchMissingPictures();
  art!.dispatchEvent(new Event("error"));
  expect(document.querySelector(".mapart")).toBeNull();
  shown(() => p.html());
  expect(document.querySelector(".mapart"), "not asked for again").toBeNull();
});

test("the round badge of a map holds its painting; its sign is for a map without one", async () => {
  expect(badge("Tower", "Art/Tower.dds")).toContain("/card/TheTower");
  expect(badge("Nowhere", "Art/Nowhere.dds")).toContain("/rune/Art/Nowhere.dds");
  expect(badge(null, null)).toContain("norune");
  await open(sessionPage(ctx.app));
  expect(document.querySelector<HTMLImageElement>(".maps .map:not(.all) .med img")?.src).toContain("/card/");
  await open(mapsPage(ctx.app));
  expect(document.querySelector("td .med .face")).not.toBeNull();
});

test("a session shows the painting of the chosen map only", async () => {
  const p = await open(sessionPage(ctx.app));
  expect(document.querySelector(".det .mapart")).toBeNull();
  await click(p, ".maps .map:not(.all)");
  expect(document.querySelector<HTMLImageElement>(".det .mapart")?.src).toContain("http://art.localhost/card/");
});

test("loot: a category is a filter, an item opens its finds", async () => {
  const p = await open(lootPage(ctx.app));
  const all = document.querySelectorAll("tbody tr").length;
  await click(p, '.shares [data-do="cat"]');
  expect(document.querySelectorAll("tbody tr").length).toBeLessThan(all);
  await click(p, "tbody tr");
  expect(ctx.calls.at(-1)![0]).toBe("get_finds");
  expect(document.querySelector(".sidepane h2")).not.toBeNull();
  expect(p.escape!()).toBe(true);
});

const lying = (name: string, count: number, chaos: number | null, more: Partial<StashRow> = {}): StashRow => ({
  base: name, name, icon: null, category: "currency", rarity: "normal", count, unit: chaos === null ? null : chaos / count, chaos, worth: chaos === null ? "untraded" : "market", ...more,
});
const tab = (index: number, name: string, rows: StashRow[]) => ({ index, name, kind: "NormalStash", folder: null, colour: "7c5436", rows });

test("stash: the same item in several tabs is one row that says where it lies", () => {
  const [orb, ring] = everything([tab(0, "A", [lying("Orb", 2, 10)]), tab(1, "B", [lying("Orb", 4, 20), lying("Ring", 1, null)])]);
  expect([orb!.count, orb!.chaos, orb!.unit, orb!.tabs]).toEqual([6, 30, 5, ["A", "B"]]);
  expect([ring!.chaos, ring!.tabs]).toEqual([null, ["B"]]);
});

test("stash: every tab with its value, a click shows only what is in it", async () => {
  const of = { ...stashes[0]!, divine: null, tabs: [tab(0, "Cheap", [lying("Scrap", 10, 5)]), tab(1, "Dear", [lying("Orb", 4, 200), lying("Ring", 1, null)]), tab(2, "Void", [])] };
  const p = await open(stashPage(fakeApp({ get_stash: [of] }).app));
  expect(texts(".stab b")).toEqual(["All tabs", "Cheap", "Dear", "Void"]);
  expect(texts(".stab .worth, .stab .none")).toEqual(["205 c", "5.0 c", "200 c", "Empty"]);
  expect(texts("tbody .item b")).toEqual(["Orb", "Scrap", "Ring"]);
  await click(p, '[data-do="order"][data-id="value"]');
  expect(texts(".stab b")).toEqual(["All tabs", "Dear", "Cheap", "Void"]);
  await click(p, '[data-do="tab"][data-id="1"]');
  expect(texts("tbody .item b")).toEqual(["Orb", "Ring"]);
  expect(texts("tbody .none")).toEqual(["No price"]);
  await click(p, '[data-do="tab"][data-id="2"]');
  expect(document.querySelector(".empty h2")!.textContent).toBe("This tab is empty");
});

test("stash: another league is a choice, and names are never markup", async () => {
  const other = { ...stashes[0]!, id: "b", league: "Keepers", tabs: [tab(0, "<img src=x>", [lying("Orb", 1, 1)])] };
  const p = await open(stashPage(fakeApp({ get_stash: [stashes[0], other] }).app));
  type(p, "stash", "b");
  expect(texts(".stab b")).toEqual(["All tabs", "<img src=x>"]);
  expect(document.querySelector("img[src=x]")).toBeNull();
});

test("the total says how sure it is and what it leaves out", () => {
  shown(() => sure({ ...allLoot, market: 30, older: 10, unpriced: 2, untraded: 1, divine: null }));
  expect(texts("li span")).toEqual(["Price of that time", "Estimated", "Traded, but no price known", "No market price"]);
  expect(texts("li b")).toEqual(["30 c", "10 c", "2 items", "1 item"]);
  shown(() => sure({ ...allLoot, market: 0, older: 0 }));
  expect(document.querySelector(".whole"), "no bar of nothing").toBeNull();
});

test("the economy names its source, and says why there is none or nothing newer", async () => {
  await open(economyPage(ctx.app));
  expect(document.querySelector(".head p")!.textContent).toContain("Allflame Currency Exchange prices");
  expect(document.body.textContent).toContain("+2% in 2 hours");
  await open(economyPage(fakeApp({ ...answers, get_prices: null }).app));
  expect(document.querySelector(".head p")!.textContent).toContain("on their way from GGG");
  await open(economyPage(fakeApp(answers, { noNewPrices: "it could not be reached" }).app));
  expect(document.querySelector(".head p")!.textContent).toMatch(/Currency Exchange prices.*There are no newer ones: it could not be reached\.$/);
});

// ---- history

test("every saved session is a row; a search finds it by name or day", async () => {
  const p = await open(historyPage(ctx.app));
  expect(document.querySelectorAll("tbody tr").length).toBe(rows.length);
  type(p, "query", "zzz");
  expect(document.querySelectorAll("tbody tr").length).toBe(0);
});

test("a session without any price adds nothing to the total and does not say 0", async () => {
  await open(historyPage(fakeApp({ get_history: [{ ...rows[0]!, id: 99, chaos: null, divine: null, perHour: null, best: null }] }).app));
  expect(document.querySelector(".head p")!.textContent).toContain("no price in total");
  expect(document.querySelector("tbody tr")!.textContent).toContain("No price");
});

test("two to four sessions are chosen to compare", async () => {
  ctx = fakeApp({ ...answers, get_history: [1, 2, 3, 4, 5].map((id) => ({ ...rows[0]!, id, started: id })) });
  const p = await open(historyPage(ctx.app));
  const marks = () => document.querySelectorAll('[aria-checked="true"]').length;
  await click(p, '.mark[data-id="1"]');
  expect(document.querySelector<HTMLButtonElement>('[data-do="compare"]')!.disabled).toBe(true);
  for (const id of [2, 3, 4, 5]) await click(p, `.mark[data-id="${id}"]`);
  expect(marks(), "four at most").toBe(4);
  await click(p, '.mark[data-id="1"]');
  expect(marks()).toBe(3);
  await click(p, '[data-do="compare"]');
  expect(ctx.calls.filter(([name]) => name === "get_session").length).toBe(3);
  expect(document.querySelector("h1")!.textContent).toBe("Compare sessions");
  expect(p.escape!()).toBe(true);
});

test("a comparison goes by Divine Orbs and marks the better one", () => {
  const s = (id: number, divine: number, chaos: number, seconds: number): SessionView => ({ ...view, id, name: `S${id}`, started: id, divine, chaos, perHour: chaos, seconds, maps: [map(1, seconds, [drop("a", 1, chaos)])] });
  // 1 div at 100 c each, then 2 div at 200 c each: twice as much, not four times.
  shown(() => comparison([s(1, 100, 100, 600), s(2, 200, 400, 300)]));
  const row = (n: number) => [...document.querySelectorAll(`.versus tbody tr:nth-child(${n}) td`)];
  expect(row(1).map((td) => td.textContent)).toEqual(["1.0 div", "2.0 div+100%"]);
  expect(row(1).map((td) => td.classList.contains("top"))).toEqual([false, true]);
  // Of average maps the shorter one is better.
  expect(row(4).map((td) => td.classList.contains("top"))).toEqual([false, true]);
  clean(document.body);
});

test("delete needs the second click", async () => {
  const p = await open(historyPage(ctx.app));
  await click(p, "tbody tr");
  ctx.calls.length = 0;
  await click(p, '[data-do="delete"]');
  expect(ctx.calls).toEqual([]);
  expect(document.body.textContent).toContain("Delete this session? This cannot be undone.");
  await click(p, '[data-do="keep"]');
  expect(document.body.textContent).not.toContain("cannot be undone");
  await click(p, '[data-do="delete"]');
  await click(p, '[data-do="delete-now"]');
  expect(ctx.calls[0]).toEqual(["delete_session", { id: view.id }]);
  expect(document.querySelector("h1")!.textContent).toBe("History");
});

test("rename trims, blank restores the date, escape leaves it", async () => {
  const p = await open(historyPage(ctx.app));
  await click(p, "tbody tr");
  ctx.app.redraw.mockImplementation(() => void shown(() => p.html()));
  ctx.calls.length = 0;
  const name = async (text: string) => {
    await click(p, '[data-do="rename"]');
    document.querySelector<HTMLInputElement>(".rename")!.value = text;
    await click(p, '[data-do="save-name"]');
  };
  await name("  Deli run  ");
  expect(ctx.calls).toEqual([["rename_session", { id: view.id, name: "Deli run" }]]);
  expect(document.querySelector("h1")!.textContent).toBe("Deli run");
  await name("   ");
  expect(ctx.calls[1]).toEqual(["rename_session", { id: view.id, name: "" }]);
  expect(document.querySelector("h1")!.textContent).toMatch(/\d\d:\d\d$/);
  await click(p, '[data-do="rename"]');
  expect(p.escape!()).toBe(true);
  expect(document.querySelector(".rename")).toBeNull();
});

test("one map is removed from the running session, after a question", async () => {
  const p = await open(sessionPage(fakeApp({}, { session: { ...view, running: true, maps: [map(1, 60, [drop("Orb", 1, 1)]), map(2, 60, [], { live: true })] } }).app));
  expect(document.querySelector('[data-do="remove"]'), "all maps are no map").toBeNull();
  await click(p, '.map[data-id="2"]');
  await click(p, '[data-do="remove"]');
  expect(document.querySelector(".ask")!.textContent).toContain("The rest of it will not count either.");
  await click(p, '.map[data-id="1"]');
  expect(document.querySelector(".ask"), "another map was not asked about").toBeNull();
  await click(p, '[data-do="remove"]');
  expect(document.querySelector(".ask")!.textContent).toBe("Remove this map and its loot? This cannot be undone.");
  expect(p.escape!()).toBe(true);
  shown(() => p.html());
  expect(document.querySelector(".ask")).toBeNull();
});

test("a removed map is asked of the program by its number, and all maps are shown again", async () => {
  const f = fakeApp({}, { session: { ...view, running: true, maps: [map(7, 60, [])] } });
  const p = await open(sessionPage(f.app));
  await click(p, '.map[data-id="7"]');
  await click(p, '[data-do="remove"]');
  await click(p, '[data-do="remove-keep"]');
  expect(f.calls).toEqual([]);
  await click(p, '[data-do="remove"]');
  await click(p, '[data-do="remove-now"]');
  expect(f.calls).toEqual([["remove_map", { id: 7 }]]);
  expect(document.querySelector(".dethead h2")!.textContent).toBe("All maps");
});

test("a saved session is read again without the removed map, and its only map has no such button", async () => {
  const two = { ...view, running: false, maps: [map(1, 60, []), map(2, 60, [])] };
  const given: Record<string, unknown> = { ...answers, get_session: two };
  const f = fakeApp(given);
  const p = await open(historyPage(f.app));
  await click(p, "tbody tr");
  await click(p, '.map[data-id="2"]');
  await click(p, '[data-do="remove"]');
  given.get_session = { ...two, maps: [two.maps[0]!] };
  await click(p, '[data-do="remove-now"]');
  expect(f.calls.slice(-2)).toEqual([["remove_map", { id: 2 }], ["get_session", { id: view.id }]]);
  expect(document.querySelectorAll(".maps .map").length).toBe(2);
  await click(p, '.map[data-id="1"]');
  expect(document.querySelector('[data-do="remove"]')).toBeNull();
});

// ---- settings

test("each control sets its own setting", () => {
  expect(changed(settings, "size", "125", false)).toEqual({ overlayScale: 1.25 });
  expect(changed(settings, "opacity", "60", false)).toEqual({ overlayOpacity: 0.6 });
  expect(changed(settings, "overlay", "on", false)).toEqual({ overlay: false });
  expect(changed(settings, "part-loot", "on", false)).toEqual({ overlayParts: { ...settings.overlayParts, loot: false } });
  expect(changed(settings, "valuableFrom", "50", false)).toEqual({ valuableFrom: 50 });
  for (const bad of ["", "-1", "x", "1e9"]) expect(changed(settings, "valuableFrom", bad, false), bad).toBeNull();
  expect(changed(settings, "unknown", "1", true)).toBeNull();
});

test("what other mods pick up counts only when it is turned on", async () => {
  expect(changed(settings, "countTaken", "on", true)).toEqual({ countTaken: true });
  await open(settingsPage(ctx.app, () => "ok"));
  expect(document.querySelector<HTMLInputElement>('[data-in="countTaken"]')!.checked).toBe(false);
  expect(texts(".part h2 span, .line > div > span")).toContain("Count what other mods pick up");
});

test("whose prices count is a choice of the leagues there are now", async () => {
  const prices = { league: "Covens", hour: 0, offers: null, divine: [], leagues: ["Covens", "Standard"] };
  const f = fakeApp({ get_storage: null, get_prices: prices });
  const p = await open(settingsPage(f.app, () => "ok"));
  expect(texts('[data-in="prices"] option')).toEqual(["Automatic", "Current league (Covens)", "Covens", "Standard"]);
  type(p, "prices", "Standard");
  expect(f.app.change).toHaveBeenCalledWith({ prices: "Standard" });
  const later = fakeApp({ get_storage: null, get_prices: prices });
  later.app.settings = { ...settings, prices: "Allflame" };
  await open(settingsPage(later.app, () => "ok"));
  expect(texts('[data-in="prices"] option').at(-1)).toBe("Allflame");
  expect(document.body.textContent).toContain("Allflame is over");
});

test("a kind of loot is left out and counted again", () => {
  expect(changed(settings, "count-map", "on", false)).toEqual({ hidden: { categories: ["map"], items: [] } });
  const out = { ...settings, hidden: { categories: ["map", "card"] as Category[], items: [] } };
  expect(changed(out, "count-map", "on", true)).toEqual({ hidden: { categories: ["card"], items: [] } });
});

test("the items left out are listed in the settings and counted again from there", async () => {
  const item = { base: "Metadata/Items/Maps/MapKeyTier16", name: "Map (Tier 16)" };
  const f = fakeApp(answers);
  f.app.settings = { ...settings, hidden: { categories: ["map"], items: [item, { base: "b", name: "Other" }] } };
  const p = await open(settingsPage(f.app, () => "ok"));
  expect(texts(".hidden-items li span")).toEqual(["Map (Tier 16)", "Other"]);
  expect(document.querySelector<HTMLInputElement>('[data-in="count-map"]')!.checked).toBe(false);
  expect(document.querySelector<HTMLInputElement>('[data-in="count-card"]')!.checked).toBe(true);
  expect(document.querySelector<HTMLInputElement>('[data-in="count-fragment"]')!.checked).toBe(true);
  await click(p, '[data-do="unhide"][data-id="0"]');
  expect(f.app.change).toHaveBeenCalledWith({ hidden: { categories: ["map"], items: [{ base: "b", name: "Other" }] } });
});

test("loot: one item is left out from its details, and the loot is read again", async () => {
  const f = fakeApp(answers);
  const p = await open(lootPage(f.app));
  await click(p, "tbody tr");
  const r = (loot as LootView).rows.find((x) => document.querySelector(".dethead h2")!.textContent === x.name)!;
  const asked = f.calls.filter(([n]) => n === "get_loot").length;
  await click(p, '[data-do="hide-item"]');
  expect(f.app.change).toHaveBeenCalledWith({ hidden: { categories: [], items: [{ base: r.base, name: r.name }] } });
  expect(f.calls.some(([n]) => n === "save_settings")).toBe(true);
  expect(f.calls.filter(([n]) => n === "get_loot").length).toBe(asked + 1);
  expect(document.querySelector(".dethead")).toBeNull();
});

test("the settings have their seven sections and every control a setting", async () => {
  await open(settingsPage(ctx.app, () => "ok"));
  clean(document.body);
  expect(texts(".part h2 span")).toEqual(["General", "Appearance", "Overlay", "Tracking", "What counts", "Pricing", "Data storage"]);
  for (const c of document.querySelectorAll<HTMLInputElement>("[data-in]")) {
    expect(changed(settings, c.dataset.in!, c.value || "1", true), c.dataset.in).not.toBeNull();
  }
});

// ---- what the review found

const at = (id: number, session: number, chaos: number | null, divine: number | null): RunView =>
  ({ ...allRuns[0]!, id, session, sessionName: `S${session}`, sessionStarted: session, name: `Map ${id}`, live: false, chaos, divine, best: null });

test("maps: every value is in Divine Orbs of its own day, written at today's price", async () => {
  const p = fakeApp({ ...answers, get_runs: [at(1, 1, 100, 100), at(2, 2, 150, 200)], get_prices: { league: "A", hour: 0, divine: [[0, 400]], leagues: ["Allflame"] } });
  const page = await open(mapsPage(p.app));
  await click(page, '[data-do="view"][data-id="runs"]');
  expect(texts("tbody td:last-child")).toEqual(["1.0 div", "300 c"]);
});

test("economy: the bars of the sessions use the same Divine Orb as the total", async () => {
  const two = [2, 1].map((id) => ({ ...rows[0]!, id, maps: 1, chaos: 1000, divine: 200 }));
  await open(economyPage(fakeApp({ ...answers, get_history: two, get_loot: { ...allLoot, divine: 400 }, get_prices: { league: "A", hour: 0, divine: [[0, 400]], leagues: ["Allflame"] } }).app));
  expect(document.querySelector('[data-k="Value per map by session"] [data-tip]')!.getAttribute("data-tip")).toContain("5.0 div");
});

test("a session that is gone is no longer a filter", async () => {
  for (const make of [economyPage, lootPage, mapsPage]) {
    const given: Record<string, unknown> = { ...answers, get_runs: [at(1, 1, 5, 100), at(2, 2, 5, 100)] };
    const p = await open(make(fakeApp(given).app));
    type(p, "session", "2");
    given.get_runs = [at(1, 1, 5, 100)];
    await open(p);
    expect(document.querySelector<HTMLSelectElement>('[data-in="session"]')!.value, make.name).toBe("");
    expect(document.querySelector(".nothing")?.textContent ?? "", make.name).not.toContain("No map has");
  }
});

test("a slow answer for a session left behind does not replace the new one", async () => {
  const slow: ((v: LootView) => void)[] = [];
  const f = fakeApp({ ...answers, get_runs: [at(1, 1, 5, 100), at(2, 2, 5, 100)] });
  const p = await open(economyPage(f.app));
  const call = f.app.call;
  f.app.call = ((name: string, args: { session?: number | null }) =>
    name === "get_loot" && args.session ? new Promise((done) => slow.push(done as never)) : call(name, args)) as typeof call;
  type(p, "session", "2");
  type(p, "session", "");
  await Promise.resolve();
  slow[0]!({ ...allLoot, market: 1, older: 0, divine: null });
  await new Promise((r) => setTimeout(r));
  shown(() => p.html());
  expect(texts(".amount")[0]).not.toBe("1");
});

test("loot: no price is not a value of 0, and finds are asked for by session and rarity and read again", async () => {
  const none = { ...rows[0]!, id: 8, chaos: null, split: [0, 0, 0, 0, 0, 0, 0, 0] };
  const f = fakeApp({ ...answers, get_history: [{ ...rows[0]!, id: 9 }, none] });
  const p = await open(lootPage(f.app));
  const tips = [...document.querySelectorAll('[data-k="by-session"] [data-tip]')].map((e) => e.getAttribute("data-tip")!);
  expect(tips.some((t) => t.endsWith("No price"))).toBe(true);
  await click(p, "tbody tr");
  const before = f.calls.filter(([n]) => n === "get_finds");
  expect(before[0]![1]).toMatchObject({ session: null, rarity: expect.any(String) });
  await p.load!();
  expect(f.calls.filter(([n]) => n === "get_finds")).toHaveLength(2);
});

test("overview: a map of the last session opens that session", async () => {
  const f = fakeApp(answers, { lastSaved: rows[0]! });
  const p = await open(overviewPage(f.app));
  await click(p, '[data-do="map"]');
  expect(f.app.open).toHaveBeenCalledWith(view.id);
});

const withCost = view.maps.find((m) => m.cost !== null)!;

test("a session: what the maps cost, and what one map was like", async () => {
  const p = await open(sessionPage(ctx.app));
  expect(texts(".strip dt")).toEqual(expect.arrayContaining(["Cost of maps", "Profit"]));
  await click(p, '[data-do="view"][data-id="cost"]');
  expect(texts(".best li")).toEqual(expect.arrayContaining([expect.stringMatching(/Chaos Orb\s*× 2\s*2\.0 c/), expect.stringMatching(/Map \(Tier 16\)\s*× 1\s*No price/)]));
  await click(p, `[data-do="map"][data-id="${withCost.id}"]`);
  expect(texts(".mods li")).toEqual(["40% more Monster Life", "Players are Cursed with Vulnerability"]);
  expect(texts(".part > h2").join()).toContain("Rare Map (Tier 16), 20% quality (pack size)");
  clean(document.body);
});

test("a session from before costs were written down keeps its old numbers and says why", async () => {
  const maps = view.maps.map((m) => ({ ...m, cost: null, costs: [], opened: null }));
  const p = await open(sessionPage(fakeApp({}, { session: { ...view, cost: null, maps } }).app));
  expect(texts(".strip dt")).toContain("Items");
  expect(texts(".strip dt")).not.toContain("Profit");
  await click(p, '[data-do="view"][data-id="cost"]');
  expect(document.querySelector(".empty")!.textContent).toContain("version 0.3.0 of the mod");
});

test("maps: what pays, by modifier and by anything else", async () => {
  const p = await open(mapsPage(ctx.app));
  await click(p, '[data-do="view"][data-id="pays"]');
  expect(texts("#pays tbody tr, [data-k=split] tbody tr").join()).toContain("#% more Monster Life");
  type(p, "way", "quantity");
  expect(texts("tbody tr").join()).toContain("80 to 99%");
  clean(document.body);
  const old = allRuns.map((r) => ({ ...r, cost: null, costs: [], opened: null }));
  const q = await open(mapsPage(fakeApp({ ...answers, get_runs: old }).app));
  expect(texts("thead th").join()).not.toContain("Profit");
  await click(q, '[data-do="view"][data-id="pays"]');
  expect(document.querySelector(".empty")!.textContent).toContain("Nothing to compare yet");
});
