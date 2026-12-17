import type { Category, StashRow, StashTab, StashView } from "../api";
import { count, esc, money, plural, time, when } from "../format";
import { CATEGORIES, categoryLabel, type Column, empty, head, itemName, PAGE, resort, search, select, type Sort, strip, table, tabs, tip, value } from "../kit";
import type { App, Page } from "../page";

/** One kind of item and the tabs it lies in. */
export interface Held extends StashRow {
  tabs: string[];
}

/** What lies in these tabs, one row per kind of item. */
export function everything(of: readonly StashTab[]): Held[] {
  const kinds = new Map<string, Held>();
  for (const t of of) {
    for (const r of t.rows) {
      const id = `${r.base}\n${r.name}\n${r.rarity}`;
      const sum = kinds.get(id);
      if (!sum) kinds.set(id, { ...r, tabs: [t.name] });
      else {
        sum.count += r.count;
        if (r.chaos !== null) sum.chaos = (sum.chaos ?? 0) + r.chaos;
        if (sum.tabs.at(-1) !== t.name) sum.tabs.push(t.name);
      }
    }
  }
  return [...kinds.values()];
}

/** In Chaos Orbs; null when there are items and none has a price. */
const worthOf = (rows: readonly StashRow[]): number | null =>
  rows.length && rows.every((r) => r.chaos === null) ? null : rows.reduce((sum, r) => sum + (r.chaos ?? 0), 0);

export function stashPage(app: App): Page {
  let all: StashView[] | null = null;
  let stash = "";
  let chosen: number | null = null;
  let order: "game" | "value" = "game";
  let only: Category | null = null;
  let query = "";
  let sort: Sort = { key: "chaos", down: true };
  let limit = PAGE;

  const entry = (id: number | null, name: string, note: string, rows: readonly StashRow[], s: StashView, most: number, colour = "") => {
    const chaos = worthOf(rows);
    const sum = !rows.length ? `<span class="none">Empty</span>` : chaos === null ? `<span class="none">No price</span>` : `<span class="worth">${money(chaos, s.divine)}</span>`;
    return `<button class="stab" data-do="tab" data-id="${id ?? ""}" data-k="tab-${id ?? "all"}" aria-pressed="${chosen === id}"${colour ? ` style="--tab:#${colour}"` : ""}><b title="${esc(name)}">${esc(name)}</b>${sum}<small>${note}</small>${id === null ? "" : `<i style="width:${most > 0 ? ((chaos ?? 0) / most) * 100 : 0}%"></i>`}</button>`;
  };

  return {
    async load() {
      all = await app.call<StashView[]>("get_stash");
    },
    html() {
      if (!all) return "";
      const line = "What lies in your stash, at the prices of now.";
      const s = all.find((x) => x.id === stash) ?? all[0];
      if (!s) {
        return head("Stash", line) + empty("Your stash has not been read yet", "Open your stash in the game and it appears here a moment later, every tab with its value. This needs version 0.2.0 or newer of the Vaalforged Tracker mod.");
      }
      const here = s.tabs.find((t) => t.index === chosen) ?? null;
      if (!here) chosen = null;
      const whole = everything(s.tabs);
      const inside = here ? everything([here]) : whole;
      const words = query.toLowerCase();
      const present = CATEGORIES.filter((c) => inside.some((r) => r.category === c.id));
      const cat = present.some((c) => c.id === only) ? only : null;
      const shown = inside.filter((r) => (!cat || r.category === cat) && (!words || r.name.toLowerCase().includes(words)));
      const values = new Map(s.tabs.map((t) => [t, worthOf(t.rows) ?? 0]));
      const listed = order === "value" ? [...s.tabs].sort((a, b) => values.get(b)! - values.get(a)!) : s.tabs;
      const most = Math.max(0, ...values.values());
      const unpriced = whole.filter((r) => r.chaos === null).length;
      const estimated = whole.reduce((sum, r) => sum + (r.worth === "older" ? (r.chaos ?? 0) : 0), 0);
      const cols: Column<Held>[] = [
        { key: "name", label: "Item", by: (r) => r.name, cell: itemName, cls: "wide" },
        { key: "category", label: "Category", by: (r) => categoryLabel(r.category), cell: (r) => categoryLabel(r.category), cls: "soft c-cat" },
        { key: "count", label: "Quantity", num: true, by: (r) => r.count, cell: (r) => count(r.count) },
        { key: "unit", label: "Each", num: true, by: (r) => r.unit, cell: (r) => (r.unit === null ? "" : money(r.unit, s.divine)), cls: "soft c-each" },
        { key: "chaos", label: "Total", num: true, by: (r) => r.chaos, cell: (r) => value(r.chaos, s.divine, r.worth) },
        ...(here ? [] : [{
          key: "tabs", label: "Tab", by: (r: Held) => r.tabs[0]!, cls: "soft c-tab",
          cell: (r: Held) => (r.tabs.length > 1 ? `<span${tip(r.tabs.join("\n"))}>${count(r.tabs.length)} tabs</span>` : esc(r.tabs[0]!)),
        }]),
      ];
      const choice = all.length > 1 ? select("stash", s.id, all.map((x, i) => [x.id, all!.some((y, j) => j !== i && y.league === x.league) ? `${x.league}, ${when(x.t)}` : x.league] as [string, string]), "Stash") : "";
      return `${head("Stash", `${line} Read ${when(s.t).replace(/^(Today|Yesterday)/, (d) => d.toLowerCase())}; open it in the game to read it again.`, choice)}
        ${strip([
          { label: "Whole stash", value: `<span class="worth">${money(worthOf(whole), s.divine)}</span>` },
          { label: "Tabs", value: count(s.tabs.length), note: ` ${count(s.tabs.filter((t) => t.rows.length).length)} in use` },
          { label: "Items", value: count(whole.reduce((n, r) => n + r.count, 0)), note: ` ${plural(whole.length, "kind")}` },
          { label: "Estimated", value: money(estimated, s.divine), tip: "Part of the total: the exchange had no price this hour, so the nearest known one counts" },
          { label: "Without a price", value: plural(unpriced, "kind"), tip: "Not in the total: the exchange does not trade them or has no price" },
        ])}
        <div class="split" data-k="split">
          <nav class="maps" data-k="tabs" aria-label="Stash tabs">${tabs("order", order, [["game", "As in the game"], ["value", "By value"]], "Order of the tabs")}
            <div class="scroll" data-k="tablist">${entry(null, "All tabs", plural(whole.length, "kind"), whole, s, most)}${listed
              .map((t) => entry(t.index, t.name, [t.rows.length ? plural(t.rows.length, "kind") : "", t.folder ? `in ${esc(t.folder)}` : ""].join(" ").trim() || "&nbsp;", t.rows, s, most, t.colour)).join("")}</div></nav>
          <section class="det" data-k="det">${inside.length
            ? `<div class="bar" data-k="bar">${search("query", query, "Find an item")}<div class="chips" role="group" aria-label="Category"><button data-do="cat" data-id="" aria-pressed="${!cat}">All</button>${present
                .map((c) => `<button data-do="cat" data-id="${c.id}" aria-pressed="${cat === c.id}">${c.short ?? c.label}</button>`).join("")}</div></div>
              ${table({ id: `stash-${s.id}-${chosen ?? "all"}`, columns: cols, rows: shown, sort, limit, key: (r) => `${r.base}\n${r.name}\n${r.rarity}`, cls: (r) => ((r.chaos ?? 0) >= app.settings.valuableFrom ? "dear" : "") })}`
            : empty(here ? "This tab is empty" : "Your stash is empty", `It was when you had it open, ${time(s.t)}.`)}</section></div>`;
    },
    act(what, b) {
      const id = b.dataset.id ?? "";
      if (what === "tab") [chosen, limit] = [id ? Number(id) : null, PAGE];
      else if (what === "order") order = id as typeof order;
      else if (what === "cat") [only, limit] = [(id || null) as Category | null, PAGE];
      else if (what === "sort") sort = resort(sort, id, !!b.dataset.down);
      else if (what === "more") limit += PAGE;
      else return false;
      app.redraw();
      return true;
    },
    input(c) {
      limit = PAGE;
      if (c.dataset.in === "query") query = c.value.trim();
      if (c.dataset.in === "stash") [stash, chosen] = [c.value, null];
      app.redraw();
    },
  };
}
