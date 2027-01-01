import type { Category, Drop, MapView, SessionView } from "../api";
import { columns, growth, pinsOf, shares, timeline } from "../charts";
import { badge, painting } from "../dom";
import { clock, count, duration, esc, money, percent, plural, time } from "../format";
import {
  button, CATEGORIES, categoryLabel, type Column, empty, head, itemName, merged, PAGE, part, resort, search, type Sort, splitOf, strip, table, tabs, tip, toggle, value,
} from "../kit";
import { killed } from "../kills-view";
import type { App, Page } from "../page";
import { costList, gain, kindOfMap, profitOf, spentOn, UNKNOWN } from "../profit";
import { done, numbersOf, pauseButton, perMap, startedText, stats, ticking } from "../sessions";

type Row = Drop & { map: string; n: number; priced?: number };

/** One session on screen, running or saved: its maps, and the loot or the charts of the chosen one. */
export class SessionDetail {
  /** `null`: all maps together. */
  chosen: number | null = null;
  private view: "loot" | "charts" | "cost" = "loot";
  private query = "";
  private only: Category | null = null;
  private valuable = false;
  /** Each pickup in a line of its own, not one line for all of a kind. */
  private single = false;
  private sort: Sort = { key: "total", down: true };
  private limit = PAGE;
  /** The chosen map is about to be removed. */
  private removing = false;

  /** `reread` gets the session again after a change; the running one comes by itself. */
  constructor(private app: App, private reread?: () => Promise<unknown>) {}

  html(s: SessionView): string {
    const m = s.maps.find((x) => x.id === this.chosen) ?? null;
    const maps = m ? [m] : s.maps;
    return `${strip(stats(numbersOf(s)))}
      <div class="split">
        <nav class="maps" data-k="maps" aria-label="Maps in this session">${this.list(s, m)}</nav>
        <section class="det" data-k="det">${this.title(s, m)}${this.view === "loot" ? this.loot(s, maps) : this.view === "cost" ? this.cost(s, m, maps) : this.charts(s, m, maps)}</section>
      </div>`;
  }

  private list(s: SessionView, chosen: MapView | null): string {
    const all = `<button class="map all" data-k="all" data-do="map" data-id="" aria-pressed="${!chosen}"><span class="med">${s.maps.length}</span><b>All maps</b><span class="worth">${money(s.chaos, s.divine)}</span><small>${duration(s.seconds)}</small></button>`;
    const rows = s.maps.map((m) => {
      const hint = `${m.name}\n${m.completed ? "Completed" : m.live ? "You are inside" : "Not completed"}, ${plural(m.drops.length, "item")}${m.ended ? `\nLeft at ${time(m.ended)}` : ""}${m.cost === null ? "" : `\nCost ${money(m.cost, s.divine)}, ${kept(profitOf(m), s.divine)}`}`;
      return `<button class="map" data-k="${m.id}" data-do="map" data-id="${m.id}" aria-pressed="${m === chosen}"${tip(hint)}><span class="med">${badge(m.name, m.rune)}</span><b>${esc(m.name)} ${done(m)}</b><span class="worth">${money(m.chaos, s.divine)}</span><small>${ticking(m.seconds, m.live)}<span>${plural(m.drops.length, "item")}</span><span>${m.live ? "" : time(m.ended ?? m.started)}</span></small></button>`;
    });
    return `${all}<div class="scroll" data-k="list">${rows.reverse().join("")}</div>`;
  }

  private title(s: SessionView, m: MapView | null): string {
    const n = m ? m.drops.length : numbersOf(s).items;
    const line = m
      ? `<b>${ticking(m.seconds, m.live)}</b> in map, <b>${plural(n, "item")}</b>, <b class="worth">${money(m.chaos, s.divine)}</b>${m.cost ? `, <b>${gain(profitOf(m), s.divine)}</b> after its cost` : ""}${m.chaos !== null && perMap(numbersOf(s)) && s.maps.length > 1 ? against(m.chaos, perMap(numbersOf(s))!) : ""}`
      : "Everything from this session";
    const tally = (m ?? s).tally;
    const [normal, magic, rare, boss] = tally?.kills ?? [];
    const counted = tally ? `. <b${tip(`Normal ${count(normal!)}\nMagic ${count(magic!)}\nRare ${count(rare!)}\nBoss ${count(boss!)}`)}>${plural(killed(tally), "monster")}</b> killed, <b>${count(tally.gold)}</b> gold` : "";
    // A saved session without maps would be nothing: that one is deleted as a whole.
    const removable = m && (s.running || s.maps.length > 1);
    if (removable && this.removing) {
      return `<header class="dethead">${painting(m.name)}<div><h2>${esc(m.name)}</h2><p class="ask">Remove this map and its loot? ${m.live ? "The rest of it will not count either. " : ""}This cannot be undone.</p></div><div class="row">${button("remove-now", "Remove map", "forged")}${button("remove-keep", "Keep")}</div></header>`;
    }
    const remove = removable ? button("remove", "Remove map", "quiet", tip("Take this map out of the session, with its time, loot and cost")) : "";
    return `<header class="dethead">${m ? painting(m.name) : ""}<div><h2>${m ? esc(m.name) : "All maps"}</h2><p>${line}${counted}</p></div>${tabs("view", this.view, [["loot", "Loot"], ["cost", m ? "Map and cost" : "Cost"], ["charts", "Charts"]], "What to show")}${remove}</header>`;
  }

  private loot(s: SessionView, maps: readonly MapView[]): string {
    const from = this.app.settings.valuableFrom;
    const all: Row[] = maps.flatMap((m) => m.drops.map((d, i) => ({ ...d, map: m.name, n: m.id * 1e5 + i })));
    const present = CATEGORIES.filter((c) => all.some((d) => d.category === c.id));
    const words = this.query.toLowerCase();
    let rows = all.filter(
      (d) => (!this.only || d.category === this.only) && (!words || d.name.toLowerCase().includes(words)),
    );
    if (!this.single) rows = merged(rows).map((d, n) => ({ ...d, map: "", n }));
    if (this.valuable) rows = rows.filter((d) => (d.chaos ?? 0) >= from);
    const cols = lootColumns(s.divine, { map: maps.length > 1 && this.single, t: this.single ? "Picked up" : "Last found" });
    const chips = `<div class="chips" role="group" aria-label="Category"><button data-do="cat" data-id="" aria-pressed="${!this.only}">All</button>${present
      .map((c) => `<button data-do="cat" data-id="${c.id}" aria-pressed="${this.only === c.id}">${c.short ?? c.label}</button>`)
      .join("")}</div>`;
    if (!all.length) {
      const live = maps.some((m) => m.live);
      return empty(live || s.running ? "Nothing picked up yet" : "Nothing picked up", live ? "Items you pick up in this map appear here at once." : "No item was picked up here.");
    }
    return `<div class="bar" data-k="bar">${search("query", this.query, "Find an item")}${chips}<span class="space"></span><span class="row">${toggle("valuable", `From ${money(from, null)}`, this.valuable)}${toggle("single", "Every pickup", this.single)}</span></div>
      ${table({
        id: `loot-${this.chosen}`, columns: cols, rows, sort: this.sort, limit: this.limit,
        key: (d) => (this.single ? d.n : `${d.base}\n${d.name}\n${d.rarity}`),
        cls: (d) => ((d.chaos ?? 0) >= from ? "dear" : ""),
      })}`;
  }

  private cost(s: SessionView, m: MapView | null, maps: readonly MapView[]): string {
    if (maps.every((x) => x.cost === null)) return empty("No cost known", `${UNKNOWN}.`);
    const spent = spentOn(maps);
    const sum = (rolling: boolean) => spent.filter((c) => c.rolling === rolling);
    const o = m?.opened;
    const like = o
      ? `${strip([
          { label: "Item quantity", value: `${o.quantity}%` },
          { label: "Item rarity", value: `${o.itemRarity}%` },
          { label: "Pack size", value: `${o.packSize}%` },
          { label: "Cost", value: money(m.cost, s.divine) },
          { label: "Profit", value: gain(profitOf(m), s.divine) },
        ])}${part(esc(kindOfMap(o)), o.mods.length ? `<ul class="mods">${o.mods.map((x) => `<li>${esc(x)}</li>`).join("")}</ul>` : `<p class="nothing">No modifiers to read.</p>`, { key: "mods" })}`
      : "";
    return `<div class="scroll charts" data-k="cost">${like}<div class="two">
      ${part("Put into the map device", costList(sum(false), s.divine, "The device took nothing."))}
      ${part(m ? "Used on this map" : "Used on the maps", costList(sum(true), s.divine, "No currency was used."))}</div></div>`;
  }

  private charts(s: SessionView, m: MapView | null, maps: readonly MapView[]): string {
    const drops = maps.flatMap((x) => x.drops);
    if (!drops.length) return empty("No charts yet", "They begin with the first item you pick up.");
    const g = growth(maps);
    const best = merged(drops).filter((d) => d.chaos !== null).slice(0, 8);
    return `<div class="scroll charts" data-k="charts">
      ${part(m ? "Value in this map" : "Value over time in maps", timeline({ ...g, divine: s.divine, height: "13rem", pins: pinsOf(maps, 5), label: "Value over time" }))}
      ${m ? "" : part("Value of each map", mapColumns(s, "8rem", "map"))}
      <div class="two">${part("Loot by category", categoryShares(splitOf(drops), s.divine, drops))}
      ${part("Most valuable", `<ol class="best">${best.map((d) => `<li>${itemName(d)}<small>${d.count > 1 ? `× ${d.count}` : ""}</small>${value(d.chaos, s.divine, d.worth)}</li>`).join("")}</ol>`)}</div></div>`;
  }

  async act(what: string, b: HTMLElement): Promise<boolean> {
    // A column of the chart names its map by its key, a row of the list by its id.
    const id = b.dataset.id ?? b.dataset.k ?? "";
    switch (what) {
      case "remove":
      case "remove-keep":
        this.removing = what === "remove";
        this.app.redraw();
        document.querySelector<HTMLElement>(`[data-do="${this.removing ? "remove-keep" : "remove"}"]`)?.focus();
        return true;
      case "remove-now": {
        const map = this.chosen;
        this.removing = false;
        await this.app.call("remove_map", { id: map });
        this.chosen = null;
        await this.reread?.();
        break;
      }
      case "map":
        this.removing = false;
        this.chosen = id ? Number(id) : null;
        this.limit = PAGE;
        break;
      case "view":
        this.view = id as typeof this.view;
        break;
      case "cat":
        this.only = (id || null) as Category | null;
        this.limit = PAGE;
        break;
      case "sort":
        this.sort = resort(this.sort, id, !!b.dataset.down);
        break;
      case "more":
        this.limit += PAGE;
        break;
      default:
        return false;
    }
    this.app.redraw();
    return true;
  }

  /** Steps back out of removing a map; `false` when there was nothing to leave. */
  escape(): boolean {
    if (!this.removing) return false;
    this.removing = false;
    this.app.redraw();
    return true;
  }

  input(c: HTMLInputElement | HTMLSelectElement): void {
    if (c.dataset.in === "query") this.query = c.value.trim();
    if (c.dataset.in === "valuable") this.valuable = (c as HTMLInputElement).checked;
    if (c.dataset.in === "single") this.single = (c as HTMLInputElement).checked;
    this.limit = PAGE;
    this.app.redraw();
  }
}

const kept = (profit: number | null, divine: number | null) => (profit === null ? "no price" : profit < 0 ? `a loss of ${money(-profit, divine)}` : `${money(profit, divine)} left`);

const against = (chaos: number, average: number) => {
  const part = chaos / average;
  return `, ${part >= 1.95 ? `${part >= 10 ? Math.round(part) : part.toFixed(1)} times the average map` : `${percent(part)} of an average map`}`;
};

export function lootColumns(divine: number | null, { map, t }: { map: boolean; t: string }): Column<Row>[] {
  const each = (d: Row) => (d.chaos === null ? null : d.chaos / (d.priced ?? d.count));
  return [
    { key: "name", label: "Item", cell: itemName, by: (d) => d.name, cls: "wide" },
    { key: "category", label: "Category", cell: (d) => categoryLabel(d.category), by: (d) => categoryLabel(d.category), cls: "soft c-cat" },
    { key: "count", label: "Quantity", num: true, cell: (d) => d.count.toLocaleString("en-US"), by: (d) => d.count },
    { key: "each", label: "Each", num: true, cell: (d) => (d.chaos === null ? "" : money(each(d), divine)), by: each, cls: "soft c-each" },
    { key: "total", label: "Total", num: true, cell: (d) => value(d.chaos, divine, d.worth), by: (d) => d.chaos },
    ...(map ? [{ key: "map", label: "Map", cell: (d: Row) => esc(d.map), by: (d: Row) => d.map, cls: "soft c-map" }] : []),
    { key: "t", label: t, num: true, cell: (d) => time(d.t), by: (d) => d.t, cls: "soft" },
  ];
}

export const mapColumns = (s: SessionView, height: string, action?: string, on?: number) =>
  columns({
    items: s.maps.map((m) => ({
      key: m.id, v: m.chaos ?? 0, on: m.live || m.id === on, ...(action ? { action } : {}),
      tip: `${m.name}${m.live ? ", now" : ""}\n${money(m.chaos, s.divine)} in ${clock(m.seconds)}`,
    })),
    divine: s.divine, height, label: "Value of each map",
    ...(s.maps.length > 1 && s.chaos ? { mean: s.chaos / s.maps.length } : {}),
  });

export function categoryShares(split: readonly number[], divine: number | null, drops: readonly { category: Category; chaos: number | null; picks?: number }[]): string {
  const sum = split.reduce((a, b) => a + b, 0);
  return shares(
    CATEGORIES.flatMap((c, i) => {
      const own = drops.filter((d) => d.category === c.id);
      if (!own.length) return [];
      const priced = own.some((d) => d.chaos !== null);
      return [{
        key: c.id, label: c.label, art: c.art, v: split[i]!, text: priced ? money(split[i]!, divine) : `<span class="none">Not priced</span>`,
        note: priced && sum ? percent(split[i]! / sum) : plural(own.reduce((n, d) => n + (d.picks ?? 1), 0), "item"),
      }];
    }).sort((a, b) => b.v - a.v),
  );
}

/** The running session. */
export function sessionPage(app: App): Page {
  const detail = new SessionDetail(app);
  let asking = false;
  let id: number | null = null;
  return {
    html() {
      const s = app.state.session;
      if (!s) {
        const last = app.state.lastSaved;
        return empty(
          "No session running",
          app.settings.autoStart ? "Open a map and one starts by itself, or start it now." : "Start one before your first map.",
          `<div class="row">${button("start", "Start session", "forged")}${last ? button("open", "See the last one", "", ` data-k="${last.id}"`) : ""}</div>`,
        );
      }
      if (s.id !== id) [id, detail.chosen, asking] = [s.id, null, false];
      const tools = asking
        ? `<span class="ask">End and save this session?</span>${button("end", "End session", "forged")}${button("keep", "Keep going")}`
        : pauseButton(s) + button("ask-end", "End session");
      const heading = head(esc(s.name ?? "Current session"), `${s.paused ? "Paused, nothing counts. " : ""}${startedText(s.started)}`, tools);
      if (!s.maps.length) return `${heading}${s.paused ? empty("Paused", "Resume the session and the next map counts again.") : empty("Waiting for a map", "Enter a map and its loot shows up here.")}`;
      return heading + detail.html(s);
    },
    act(what, b) {
      if (what === "ask-end" || what === "keep") {
        // Nothing to lose without maps: it is not even kept.
        if (what === "ask-end" && !app.state.session?.maps.length) return app.call("end_session");
        asking = what === "ask-end";
        app.redraw();
        return true;
      }
      return detail.act(what, b);
    },
    input: (c) => detail.input(c),
    escape() {
      if (!asking) return detail.escape();
      asking = false;
      app.redraw();
      return true;
    },
  };
}
