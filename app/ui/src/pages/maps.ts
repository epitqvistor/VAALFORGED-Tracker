import type { LootView, PricesView, RunView } from "../api";
import { columns } from "../charts";
import { badge, painting } from "../dom";
import { clock, day, esc, money, plural, signed, time } from "../format";
import { button, type Column, empty, head, itemName, PAGE, part, resort, search, select, type Sort, strip, table, tabs, tip, value } from "../kit";
import type { App, Page } from "../page";
import { comparable, COST, costList, finding, gain, type Group, groups, mean, PROFIT, profitOf, spentOn, UNKNOWN, type Way, WAYS } from "../profit";
import { carried, COMPLETED, done, ticking, title } from "../sessions";

/** All runs of one map. */
export interface Kind {
  name: string;
  rune: string | null;
  runs: RunView[];
  completed: number;
  seconds: number;
  /** `null`: nothing found there has a price. */
  chaos: number | null;
  each: number | null;
  perHour: number | null;
  best: number | null;
  /** Both per run, of those maps whose cost is known. */
  cost: number | null;
  profit: number | null;
}

/** Says which maps an average of costs is made of, when it is not all of them. */
const partly = (runs: readonly RunView[]) => {
  const known = runs.filter((r) => r.cost !== null).length;
  return known < runs.length ? `.\nOnly of the ${known} in ${runs.length} maps whose cost is known` : "";
};

/** Before this much time in a map, its value per hour would be chance. */
const HOURLY_FROM = 600;

export function kinds(runs: readonly RunView[]): Kind[] {
  const all = new Map<string, RunView[]>();
  for (const r of runs) {
    const own = all.get(r.name);
    if (own) own.push(r);
    else all.set(r.name, [r]);
  }
  return [...all].map(([name, own]) => {
    const seconds = own.reduce((n, r) => n + r.seconds, 0);
    const values = own.filter((r) => r.chaos !== null).map((r) => r.chaos!);
    const chaos = values.length ? values.reduce((a, b) => a + b, 0) : null;
    return {
      name, rune: own.find((r) => r.rune)?.rune ?? null, runs: own, completed: own.filter((r) => r.completed).length, seconds, chaos,
      each: chaos === null ? null : chaos / own.length,
      perHour: chaos === null || seconds < HOURLY_FROM ? null : (chaos / seconds) * 3600,
      best: values.length ? Math.max(...values) : null,
      cost: mean(own, (r) => r.cost), profit: mean(own, profitOf),
    };
  });
}

/** A choice of one session or all of them; the newest first. */
/** The session to look at; all of them when it was deleted or joined to another. */
export const stillThere = (runs: readonly RunView[], session: string) => (runs.some((r) => String(r.session) === session) ? session : "");

export function sessionChoice(runs: readonly RunView[], now: string): string {
  const seen = new Map<number, RunView>();
  for (const r of runs) seen.set(r.session, r);
  const all = [...seen.values()].sort((a, b) => b.sessionStarted - a.sessionStarted);
  return select("session", now, [["", "All sessions"], ...all.map((r) => [String(r.session), title({ name: r.sessionName, started: r.sessionStarted })] as [string, string])], "Session");
}

export function mapsPage(app: App): Page {
  let runs: RunView[] | null = null;
  let loot: LootView | null = null;
  let view: "kinds" | "runs" | "pays" = "kinds";
  let way: Way = "mods";
  let session = "";
  let query = "";
  let chosen: string | null = null;
  /** The richest map lies open at first; not again once the player closed it. */
  let opened = false;
  let sorts: Record<"kinds" | "runs" | "pays", Sort> = { pays: { key: "profit", down: true }, kinds: { key: "each", down: true }, runs: { key: "started", down: true } };
  let limit = PAGE;

  const shown = () => {
    const words = query.toLowerCase();
    return (runs ?? []).filter((r) => (!session || r.session === Number(session)) && (!words || r.name.toLowerCase().includes(words)));
  };
  const loadLoot = async () => {
    const [want, from] = [chosen, session];
    const got = want === null ? null : await app.call<LootView>("get_loot", { map: want, session: session ? Number(session) : null });
    if (chosen === want && session === from) loot = got;
  };

  const side = (k: Kind, divine: number | null): string => {
    const own = [...k.runs].sort((a, b) => a.started - b.started).slice(-40);
    const gave = loot?.rows.slice(0, 12) ?? [];
    return `<aside class="sidepane" data-k="side"><header class="dethead">${painting(k.name) || `<span class="med big">${badge(k.name, k.rune)}</span>`}<div><h2>${esc(k.name)}</h2><p><b>${plural(k.runs.length, "run")}</b>, <b>${k.completed}</b> completed</p></div></header>
      <div class="scroll" data-k="side-${esc(k.name)}">
      ${strip([
        { label: "Per run", value: money(k.each, divine) },
        k.cost === null ? { label: "Best run", value: money(k.best, divine) } : { label: "Profit", value: gain(k.profit, divine), tip: `${PROFIT}, per run.\nCost ${money(k.cost, divine)} a map${partly(k.runs)}` },
        { label: "Time", value: clock(k.seconds / k.runs.length), tip: "On average" },
      ])}
      ${part(k.runs.length > 40 ? "Last 40 runs" : "Every run", columns({
        items: own.map((r) => ({ key: r.id, v: r.chaos ?? 0, on: r.live, tip: `${day(r.started)}, ${time(r.started)}\n${money(r.chaos, divine)} in ${clock(r.seconds)}` })),
        divine, height: "6.5rem", label: `Value of each ${k.name}`, ...(k.each && k.runs.length > 1 ? { mean: k.each } : {}),
      }))}
      ${part("What it gave", gave.length
        ? `<ol class="best">${gave.map((r) => `<li data-k="${esc(r.base + r.name + r.rarity)}">${itemName(r)}<small>${r.count > 1 ? `× ${r.count.toLocaleString("en-US")}` : ""}</small>${value(r.chaos, loot!.divine, r.worth)}</li>`).join("")}</ol>`
        : `<p class="nothing">Nothing was picked up here.</p>`)}
      ${k.cost === null ? "" : part("What it cost", costList(spentOn(k.runs).slice(0, 8), divine, "Nothing went into these maps."))}
      </div></aside>`;
  };

  return {
    async load() {
      const [all, prices] = await Promise.all([app.call<RunView[]>("get_runs"), app.call<PricesView | null>("get_prices")]);
      runs = carried([...all].reverse(), prices).reverse();
      session = stillThere(runs, session);
      if (chosen !== null && !runs.some((r) => r.name === chosen)) chosen = null;
      if (!opened && runs.length) {
        opened = true;
        chosen = kinds(runs).reduce((a, k) => ((k.each ?? -1) > (a.each ?? -1) ? k : a)).name;
      }
      await loadLoot();
    },
    html() {
      if (!runs) return "";
      const line = "Every map you ran, and what it was worth.";
      if (!runs.length) return head("Maps", line) + empty("No maps yet", "The first map you open shows up here.");
      // The running map was read a while ago; its clock went on.
      const now = app.state.session?.maps.at(-1);
      const rows = shown().map((r) => (r.live && now?.id === r.id ? { ...r, seconds: now.seconds } : r));
      const divine = runs.find((r) => r.divine)?.divine ?? null;
      const byKind = kinds(rows);
      const pick = byKind.find((k) => k.name === chosen);
      const values = rows.filter((r) => r.chaos !== null && !r.live);
      const extreme = (better: (a: number, b: number) => boolean) => values.reduce<RunView | null>((a, r) => (a && !better(r.chaos!, a.chaos!) ? a : r), null);
      const high = extreme((a, b) => a > b);
      const low = extreme((a, b) => a < b);
      const seconds = rows.reduce((n, r) => n + r.seconds, 0);
      const priced = rows.some((r) => r.chaos !== null);
      const sum = rows.reduce((n, r) => n + (r.chaos ?? 0), 0);
      const known = rows.filter((r) => r.cost !== null).length;
      const costed = known > 0;
      const runTip = (r: RunView) => `${r.name}, ${day(r.started)} at ${time(r.started)}\n${clock(r.seconds)} inside`;
      const numbers = strip([
        { label: "Maps", value: rows.length.toLocaleString("en-US"), note: `${rows.filter((r) => r.completed).length} completed`, tip: COMPLETED },
        { label: "Average time", value: rows.length ? clock(seconds / rows.length) : "0:00" },
        { label: "Average value", value: money(priced ? sum / rows.length : null, divine) },
        ...(costed ? [{ label: "Average cost", value: money(mean(rows, (r) => r.cost), divine), note: known < rows.length ? `${known} maps` : "", tip: COST + partly(rows) }, { label: "Average profit", value: gain(mean(rows, profitOf), divine), note: known < rows.length ? `${known} maps` : "", tip: PROFIT + partly(rows) }] : []),
        ...(high && low && high !== low
          ? [
              { label: "Best map", value: money(high.chaos, divine), note: esc(high.name), tip: runTip(high) },
              { label: "Poorest map", value: money(low.chaos, divine), note: esc(low.name), tip: runTip(low) },
            ]
          : []),
      ]);
      const most = Math.max(...byKind.map((k) => k.each ?? 0), 1);
      const kindCols: Column<Kind>[] = [
        { key: "name", label: "Map", cls: "wide", by: (k) => k.name, cell: (k) => `<span class="item"><span class="med small">${badge(k.name, k.rune)}</span><b>${esc(k.name)}</b></span>` },
        { key: "runs", label: "Runs", num: true, by: (k) => k.runs.length, cell: (k) => String(k.runs.length) },
        { key: "completed", label: "Completed", num: true, by: (k) => k.completed, cell: (k) => String(k.completed), cls: "soft c-done" },
        { key: "time", label: "Average time", num: true, by: (k) => k.seconds / k.runs.length, cell: (k) => clock(k.seconds / k.runs.length) },
        { key: "best", label: "Best run", num: true, by: (k) => k.best, cell: (k) => money(k.best, divine), cls: "soft c-best" },
        { key: "hour", label: "Per hour", num: true, by: (k) => k.perHour, cell: (k) => (k.perHour === null ? `<span class="none"${tip("Shown after 10 minutes in this map")}>–</span>` : money(k.perHour, divine)), cls: "c-hour" },
        ...(costed ? [{ key: "cost", label: "Cost", num: true, by: (k: Kind) => k.cost, cell: (k: Kind) => (k.cost === null ? "–" : money(k.cost, divine)), cls: "soft c-cost" }, { key: "profit", label: "Profit per run", num: true, by: (k: Kind) => k.profit, cell: (k: Kind) => `<span${tip(PROFIT + partly(k.runs))}>${gain(k.profit, divine)}</span>` }] : []),
        { key: "each", label: "Value per run", num: true, by: (k) => k.each, cls: "barcell", cell: (k) => `<span class="worth">${money(k.each, divine)}</span><span class="track"><i style="width:${(((k.each ?? 0) / most) * 100).toFixed(1)}%"></i></span>` },
      ];
      const runCols: Column<RunView>[] = [
        { key: "name", label: "Map", cls: "wide", by: (r) => r.name, cell: (r) => `<span class="item"><span class="med small">${badge(r.name, r.rune)}</span><b>${esc(r.name)} ${done(r)}</b></span>` },
        { key: "started", label: "Entered", by: (r) => r.started, cell: (r) => `${day(r.started)}, ${time(r.started)}`, cls: "soft", first: "down" },
        { key: "session", label: "Session", by: (r) => r.sessionStarted, cell: (r) => esc(title({ name: r.sessionName, started: r.sessionStarted })), cls: "soft c-ses", first: "down" },
        { key: "time", label: "Time inside", num: true, by: (r) => r.seconds, cell: (r) => ticking(r.seconds, r.live) },
        { key: "items", label: "Items", num: true, by: (r) => r.items, cell: (r) => String(r.items) },
        { key: "best", label: "Best drop", by: (r) => r.best?.chaos ?? null, cell: (r) => (r.best ? itemName(r.best) : ""), cls: "c-drop", first: "down" },
        ...(costed
          ? [
              ...([["quantity", "Quantity"], ["itemRarity", "Rarity"], ["packSize", "Pack size"]] as const).map(([key, label]) => ({
                key, label, num: true, by: (r: RunView) => r.opened?.[key] ?? null, cell: (r: RunView) => (r.opened ? `${r.opened[key]}%` : `<span class="none"${tip(UNKNOWN)}>–</span>`), cls: "soft c-roll",
              })),
              { key: "cost", label: "Cost", num: true, by: (r: RunView) => r.cost, cell: (r: RunView) => (r.cost === null ? "–" : money(r.cost, divine)), cls: "soft c-cost" },
            ]
          : []),
        { key: "chaos", label: "Value", num: true, by: (r) => r.chaos, cell: (r) => `<span class="worth">${money(r.chaos, divine)}</span>` },
        ...(costed ? [{ key: "profit", label: "Profit", num: true, by: profitOf, cell: (r: RunView) => gain(profitOf(r), divine) }] : []),
      ];
      const payCols: Column<Group>[] = [
        { key: "label", label: WAYS.find(([id]) => id === way)![1], cls: "wide", by: (g) => g.key, cell: (g) => `<b title="${esc(g.label)}">${esc(g.label)}</b>` },
        { key: "runs", label: "Runs", num: true, by: (g) => g.runs, cell: (g) => String(g.runs) },
        { key: "time", label: "Average time", num: true, by: (g) => g.seconds, cell: (g) => clock(g.seconds), cls: "soft" },
        { key: "cost", label: "Cost", num: true, by: (g) => g.cost, cell: (g) => money(g.cost, divine), cls: "soft" },
        { key: "chaos", label: "Value", num: true, by: (g) => g.chaos, cell: (g) => `<span class="worth">${money(g.chaos, divine)}</span>` },
        { key: "profit", label: "Profit per run", num: true, by: (g) => g.profit, cell: (g) => gain(g.profit, divine) },
        { key: "hour", label: "Profit per hour", num: true, by: (g) => g.perHour, cell: (g) => (g.perHour === null ? `<span class="none"${tip("Shown after 10 minutes in such maps")}>–</span>` : gain(g.perHour, divine)) },
        { key: "ahead", label: "Against other maps", num: true, by: (g) => g.ahead, cell: (g) => (g.ahead === null ? `<span class="none"${tip("Every map is like this")}>–</span>` : g.sure ? gain(g.ahead, divine) : `<span class="soft"${tip("May be chance: too few maps, or single drops decide it")}>${signed(g.ahead, divine)} ?</span>`) },
      ];
      const viewTabs = tabs("view", view, [["kinds", "By map"], ["runs", "Every run"], ["pays", "What pays"]], "What to list");
      if (view === "pays") {
        const all = groups(rows, way);
        return `${head("Maps", line, sessionChoice(runs, session))}${numbers}
          <div class="bar" data-k="bar">${viewTabs}${search("query", query, "Find a map")}<span class="space"></span><span class="soft">Compare by</span>${select("way", way, WAYS.map(([id, label]) => [id, label]), "Compare by")}</div>
          ${comparable(rows).length
            ? `<p class="say" data-k="say">${finding(all, divine)}</p><div class="split alone" data-k="split">${table({ id: "pays", columns: payCols, rows: all, sort: sorts.pays, key: (g) => g.key, cls: (g) => (g.sure ? "" : "few"), limit, none: "None of these maps had one." })}</div>`
            : empty("Nothing to compare yet", `Modifiers, quantity and cost are written down for every map you open from now on. ${UNKNOWN}.`)}`;
      }
      const none = "No map has that name.";
      const list =
        view === "kinds"
          ? table({ id: "kinds", columns: kindCols, rows: byKind, sort: sorts.kinds, key: (k) => k.name, pick: "kind", chosen: (k) => k.name === chosen, limit, none })
          : table({ id: "runs", columns: runCols, rows, sort: sorts.runs, key: (r) => r.id, pick: "run", chosen: (r) => r.name === chosen, limit, none });
      return `${head("Maps", line, sessionChoice(runs, session))}${numbers}
        <div class="bar" data-k="bar">${viewTabs}${search("query", query, "Find a map")}<span class="space"></span>${pick ? button("unpick", "Close details", "quiet") : `<span class="soft">Choose a map to see what it gave</span>`}</div>
        <div class="split right${pick ? "" : " alone"}" data-k="split">${list}${pick ? side(pick, divine) : ""}</div>`;
    },
    async act(what, b) {
      const id = b.dataset.id ?? "";
      if (what === "view") [view, limit] = [id as typeof view, PAGE];
      else if (what === "sort") sorts = { ...sorts, [view]: resort(sorts[view], id, !!b.dataset.down) };
      else if (what === "more") limit += PAGE;
      else if (what === "unpick") chosen = null;
      else if (what === "kind" || what === "run") {
        const name = what === "kind" ? b.dataset.k! : runs!.find((r) => r.id === Number(b.dataset.k))!.name;
        chosen = chosen === name ? null : name;
        await loadLoot();
      } else return false;
      app.redraw();
      return true;
    },
    input(c) {
      if (c.dataset.in === "query") query = c.value.trim();
      if (c.dataset.in === "session") session = c.value;
      if (c.dataset.in === "way") [way, sorts] = [c.value as Way, { ...sorts, pays: { key: "profit", down: true } }];
      limit = PAGE;
      app.redraw();
      if (c.dataset.in === "session" && chosen !== null) void loadLoot().then(app.redraw);
    },
    escape() {
      if (chosen === null) return false;
      chosen = null;
      app.redraw();
      return true;
    },
  };
}
