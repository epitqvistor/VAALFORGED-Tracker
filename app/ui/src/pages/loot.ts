import type { Category, Find, HistoryRow, LootRow, LootView, PricesView, RunView } from "../api";
import { columns, shares, spark } from "../charts";
import { icon } from "../dom";
import { change, count, day, esc, money, percent, plural, time } from "../format";
import { button, CATEGORIES, categoryLabel, type Column, empty, head, itemName, PAGE, part, resort, search, type Sort, splitOf, table, value } from "../kit";
import type { App, Page } from "../page";
import { carried, rowOf, title } from "../sessions";
import { sessionChoice, stillThere } from "./maps";

/** The value of every session by category, oldest first, the running one last. */
export async function sessionValues(app: App): Promise<HistoryRow[]> {
  const [saved, prices] = await Promise.all([app.call<HistoryRow[]>("get_history"), app.call<PricesView | null>("get_prices")]);
  const s = app.state.session;
  return carried([...(s ? [rowOf(s)] : []), ...saved], prices).reverse();
}

export function lootPage(app: App): Page {
  let all: LootView | null = null;
  let runs: RunView[] = [];
  let sessions: HistoryRow[] = [];
  let session = "";
  let only: Category | null = null;
  let query = "";
  let sort: Sort = { key: "chaos", down: true };
  let limit = PAGE;
  let chosen: LootRow | null = null;
  let finds: Find[] = [];
  const id = (r: LootRow) => `${r.base}\n${r.name}\n${r.rarity}`;

  const findsOf = (r: LootRow) =>
    app.call<Find[]>("get_finds", { base: r.base, name: r.name, rarity: r.rarity, session: session ? Number(session) : null });
  const fetchLoot = async () => {
    const want = session;
    const got = await app.call<LootView>("get_loot", { session: want ? Number(want) : null, map: null });
    if (session !== want) return;
    all = got;
    chosen = all.rows.find((r) => chosen && id(r) === id(chosen)) ?? null;
    if (chosen) finds = await findsOf(chosen);
  };

  const side = (r: LootRow, divine: number | null): string => {
    const moved = r.unit !== null && r.now !== null ? change(r.now, r.unit) : null;
    return `<aside class="sidepane" data-k="side"><header class="dethead"><span class="bigpic">${r.icon ? icon(r) : ""}</span><div><h2>${esc(r.name)}</h2><p>${categoryLabel(r.category)}</p></div></header>
      <div class="scroll" data-k="side-${esc(id(r))}"><dl class="facts">
        <div><dt>Found</dt><dd>${count(r.count)} in ${r.count > r.picks ? `${plural(r.picks, "pickup")}, ` : ""}${plural(r.maps, "map")}</dd></div>
        <div><dt>Worth when found</dt><dd>${value(r.chaos, divine, r.worth)}</dd></div>
        ${r.unit === null ? "" : `<div><dt>One of them then</dt><dd>${money(r.unit, divine)}</dd></div>`}
        ${r.now === null ? "" : `<div><dt>One of them now</dt><dd>${money(r.now, divine)}${moved ? ` <small>${moved}</small>` : ""}</dd></div>`}
      </dl>
      <p class="leave">${button("hide-item", "Don't count it", "quiet")}<small>Leaves it out of the loot, its value and your history. Settings can count it again.</small></p>
      ${r.trend.length > 2 ? part("Price, last hours", `<div class="sparkbox">${spark(r.trend)}<span>${money(Math.max(...r.trend), null)}</span><span>${money(Math.min(...r.trend), null)}</span></div>`) : ""}
      ${part(finds.length >= 200 ? "Last 200 finds" : "Every find", `<ol class="log wide">${finds.map((f, i) => `<li data-k="${f.t}-${i}"><time>${day(f.t)}, ${time(f.t)}</time><span>${f.count > 1 ? `${count(f.count)} in ` : ""}<b>${esc(f.map)}</b></span><i class="worth">${f.chaos === null ? "" : money(f.chaos, f.divine)}</i></li>`).join("")}</ol>`)}</div></aside>`;
  };

  const read = async () => {
    [runs, sessions] = await Promise.all([app.call<RunView[]>("get_runs"), sessionValues(app)]);
    session = stillThere(runs, session);
    await fetchLoot();
  };

  return {
    load: read,
    html() {
      if (!all) return "";
      const line = "Everything you picked up in maps.";
      if (!sessions.some((s) => s.items)) return head("Loot", line) + empty("No loot yet", "Items you pick up from the ground in maps are collected here.");
      const { rows, divine } = all;
      const sum = all.market + all.older;
      const words = query.toLowerCase();
      const shown = rows.filter((r) => (!only || r.category === only) && (!words || r.name.toLowerCase().includes(words)));
      const split = splitOf(rows);
      const parts = CATEGORIES.flatMap((c, i) => {
        const own = rows.filter((r) => r.category === c.id);
        if (!own.length) return [];
        const n = own.reduce((a, r) => a + r.picks, 0);
        const priced = own.some((r) => r.chaos !== null);
        return [{
          key: c.id, label: c.short ?? c.label, art: c.art, v: split[i]!, on: only === c.id,
          text: priced ? money(split[i]!, divine) : `<span class="none">Not priced</span>`,
          note: `${plural(n, "pickup")}${priced && sum ? `, ${percent(split[i]! / sum)}` : ""}`,
        }];
      });
      const at = only ? CATEGORIES.findIndex((c) => c.id === only) : -1;
      const own = session ? [] : sessions.slice(-24);
      const worth = (s: HistoryRow) => (at < 0 ? (s.chaos ?? 0) : s.split[at]!);
      const cols: Column<LootRow>[] = [
        { key: "name", label: "Item", by: (r) => r.name, cell: itemName, cls: "wide" },
        { key: "category", label: "Category", by: (r) => categoryLabel(r.category), cell: (r) => categoryLabel(r.category), cls: "soft c-cat" },
        { key: "count", label: "Quantity", num: true, by: (r) => r.count, cell: (r) => count(r.count) },
        { key: "picks", label: "Finds", num: true, by: (r) => r.picks, cell: (r) => count(r.picks), cls: "soft c-picks" },
        { key: "unit", label: "Each", num: true, by: (r) => r.unit, cell: (r) => (r.unit === null ? "" : money(r.unit, divine)), cls: "soft c-each" },
        { key: "chaos", label: "Total", num: true, by: (r) => r.chaos, cell: (r) => value(r.chaos, divine, r.worth) },
        { key: "last", label: "Last found", num: true, by: (r) => r.last, cell: (r) => `${day(r.last)}, ${time(r.last)}`, cls: "soft c-last" },
      ];
      return `${head("Loot", line, sessionChoice(runs, session))}
        <div class="split three${chosen ? "" : " alone"}" data-k="split">
          <nav class="cats scroll" data-k="cats" aria-label="Categories"><button class="allcats" data-do="cat" data-id="" aria-pressed="${!only}"><b>All loot</b><span class="worth">${money(rows.some((r) => r.chaos !== null) ? sum : null, divine)}</span></button>
            ${shares(parts, "cat")}
            ${own.length > 1 ? part(only ? `${categoryLabel(only)} by session` : "Value by session", columns({
              items: own.map((s) => ({ key: s.id, v: worth(s), tip: `${title(s)}\n${at < 0 ? money(s.chaos, s.divine) : worth(s) ? money(worth(s), s.divine) : "Nothing with a price"}` })),
              divine, height: "5.5rem", label: "Value by session",
            }), { key: "by-session" }) : ""}</nav>
          <section class="det" data-k="det"><div class="bar" data-k="bar">${search("query", query, "Find an item")}<span class="soft">${plural(shown.length, "different item")}</span><span class="space"></span>${chosen ? button("unpick", "Close details", "quiet") : ""}</div>
          ${table({ id: `loot-${only ?? "all"}`, columns: cols, rows: shown, sort, key: id, pick: "item", chosen: (r) => r === chosen, limit, cls: (r) => ((r.unit ?? 0) >= app.settings.valuableFrom ? "dear" : "") })}</section>
          ${chosen ? side(chosen, divine) : ""}</div>`;
    },
    async act(what, b) {
      if (what === "cat") [only, limit] = [(b.dataset.id || null) as Category | null, PAGE];
      else if (what === "sort") sort = resort(sort, b.dataset.id!, !!b.dataset.down);
      else if (what === "more") limit += PAGE;
      else if (what === "unpick") chosen = null;
      else if (what === "hide-item" && chosen) {
        const h = app.settings.hidden;
        const hidden = { ...h, items: [...h.items, { base: chosen.base, name: chosen.name }] };
        app.change({ hidden });
        await app.call("save_settings", { settings: { ...app.settings, hidden } });
        chosen = null;
        await read();
      }
      else if (what === "item") {
        const r = all!.rows.find((x) => id(x) === b.dataset.k)!;
        if (chosen === r) chosen = null;
        else {
          finds = await findsOf(r);
          chosen = r;
        }
      } else return false;
      app.redraw();
      return true;
    },
    input(c) {
      limit = PAGE;
      if (c.dataset.in === "query") query = c.value.trim();
      if (c.dataset.in === "session") {
        session = c.value;
        chosen = null;
        return fetchLoot().then(app.redraw);
      }
      app.redraw();
    },
    escape() {
      if (!chosen) return false;
      chosen = null;
      app.redraw();
      return true;
    },
  };
}
