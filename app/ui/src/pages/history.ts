import type { HistoryRow, PricesView, SessionView } from "../api";
import { columns, growth, together } from "../charts";
import { change, clock, duration, esc, money, plural, signed, time, when } from "../format";
import { button, CATEGORIES, type Column, empty, head, PAGE, part, resort, search, type Sort, splitOf, table, tip } from "../kit";
import type { App, Page } from "../page";
import { gain, PROFIT, profitOf } from "../profit";
import { carried, type Numbers, numbersOf, perMap, startedText, title, trend } from "../sessions";
import { SessionDetail } from "./session";

/** Sessions side by side at most: four colours can still be told apart. */
export const MOST = 4;

export interface HistoryPage extends Page {
  show(id: number): Promise<void>;
}

export function historyPage(app: App): HistoryPage {
  let rows: HistoryRow[] | null = null;
  let query = "";
  let sort: Sort = { key: "started", down: true };
  let limit = PAGE;
  const marked = new Set<number>();
  let saved: Saved | null = null;
  let compared: SessionView[] | null = null;

  const list = (): string => {
    const all = rows!;
    if (!all.length) return head("History", "Every session you ended.") + empty("No saved sessions yet", "A session is saved when you end it.");
    const divine = all.find((r) => r.divine)?.divine ?? null;
    const words = query.toLowerCase();
    const shown = all.filter((r) => !words || title(r).toLowerCase().includes(words) || when(r.started).toLowerCase().includes(words));
    const sum = all.some((r) => r.chaos !== null) ? all.reduce((n, r) => n + (r.chaos ?? 0), 0) : null;
    const maps = all.reduce((n, r) => n + r.maps, 0);
    const cols: Column<HistoryRow>[] = [
      {
        key: "mark", label: "", cls: "c-mark",
        cell: (r) => `<button class="mark" role="checkbox" aria-checked="${marked.has(r.id)}" data-do="mark" data-id="${r.id}" aria-label="Compare ${esc(title(r))}"${tip(marked.has(r.id) || marked.size < MOST ? "Choose to compare" : `${MOST} at most`)}></button>`,
      },
      { key: "started", label: "Session", cls: "wide two-line", by: (r) => r.started, first: "down", cell: (r) => `<b>${esc(title(r))}</b>${r.name ? `<small>${when(r.started)}</small>` : ""}` },
      { key: "seconds", label: "Time in maps", num: true, by: (r) => r.seconds, cell: (r) => duration(r.seconds) },
      { key: "maps", label: "Maps", num: true, by: (r) => r.maps, cell: (r) => String(r.maps) },
      { key: "items", label: "Items", num: true, by: (r) => r.items, cell: (r) => r.items.toLocaleString("en-US"), cls: "soft c-items" },
      { key: "bars", label: "Its maps", cell: bars, cls: "c-bars" },
      { key: "each", label: "Per map", num: true, by: perMap, cell: (r) => money(perMap(r), divine), cls: "soft" },
      { key: "perHour", label: "Per hour", num: true, by: (r) => r.perHour, cell: (r) => (r.perHour === null ? `<span class="none"${tip("Shown after 10 minutes in maps")}>–</span>` : money(r.perHour, divine)) },
      { key: "chaos", label: "Value", num: true, by: (r) => r.chaos, cell: (r) => `<span class="worth">${money(r.chaos, divine)}</span>` },
      ...(all.some((r) => r.cost !== null)
        ? [{ key: "profit", label: "Profit", num: true, by: profitOf, cell: (r: HistoryRow) => `<span${r.cost !== null && r.costed < r.maps ? tip(`${PROFIT}.\nThe cost of ${plural(r.maps - r.costed, "map")} is not known`) : ""}>${gain(profitOf(r), divine)}</span>` }]
        : []),
    ];
    const hourly = all.filter((r) => r.perHour !== null).slice(0, 30).reverse();
    const tools = marked.size
      ? `<span class="ask">${marked.size} chosen</span>${button("compare", marked.size < 2 ? "Choose one more" : "Compare", "forged", marked.size < 2 ? " disabled" : "")}${button("unmark", "Clear", "quiet")}`
      : "";
    return `${head("History", `<b>${plural(all.length, "session")}</b>, <b>${plural(maps, "map")}</b>, ${sum === null ? "no price" : `<b class="worth">${money(sum, divine)}</b>`} in total`, tools)}
      ${hourly.length > 1 ? part("Value per hour, session by session", `<p class="say">${trend(hourly)}</p>${columns({
        items: hourly.map((r) => ({ key: r.id, v: r.perHour!, action: "open", on: marked.has(r.id), tip: `${title(r)}\n${money(r.perHour, divine)} per hour, ${plural(r.maps, "map")}` })),
        divine, height: "clamp(4rem, 13vh, 8rem)", label: "Value per hour by session",
      })}`, { key: "trend" }) : ""}
      <div class="bar" data-k="bar">${search("query", query, "Find a session")}<span class="space"></span><span class="soft">${all.length > 1 ? "Tick two or more to compare them" : ""}</span></div>
      ${table({ id: "history", columns: cols, rows: shown, sort, key: (r) => r.id, pick: "open", cls: (r) => (marked.has(r.id) ? "marked" : ""), limit, none: "No session has that name or date." })}`;
  };

  const page: HistoryPage = {
    async load() {
      const [all, prices] = await Promise.all([app.call<HistoryRow[]>("get_history"), app.call<PricesView | null>("get_prices")]);
      rows = carried(all, prices);
      // Deleted elsewhere, by a reset.
      if (saved && !rows.some((r) => r.id === saved!.id)) saved = null;
      if (compared && !compared.every((s) => rows!.some((r) => r.id === s.id))) compared = null;
      for (const id of marked) if (!rows.some((r) => r.id === id)) marked.delete(id);
    },
    async show(id) {
      const view = await app.call<SessionView>("get_session", { id });
      compared = null;
      saved = new Saved(app, view, async () => {
        saved = null;
        await page.load!();
        app.redraw();
      });
    },
    html: () => (saved ? saved.html() : compared ? comparison(compared) : rows ? list() : ""),
    async act(what, b) {
      if (saved && (await saved.act(what, b))) return true;
      switch (what) {
        case "back":
          [saved, compared] = [null, null];
          await page.load!();
          break;
        case "open":
          await page.show(Number(b.dataset.k));
          break;
        case "mark": {
          const id = Number(b.dataset.id);
          if (!marked.delete(id) && marked.size < MOST) marked.add(id);
          break;
        }
        case "unmark":
          marked.clear();
          break;
        case "compare":
          compared = (await Promise.all([...marked].map((id) => app.call<SessionView>("get_session", { id })))).sort((x, y) => x.started - y.started);
          break;
        case "sort":
          sort = resort(sort, b.dataset.id!, !!b.dataset.down);
          break;
        case "more":
          limit += PAGE;
          break;
        default:
          return false;
      }
      app.redraw();
      return true;
    },
    input(c) {
      if (saved) return saved.input(c);
      query = c.value.trim();
      limit = PAGE;
      app.redraw();
    },
    escape() {
      if (saved?.escape()) return true;
      if (!saved && !compared) return false;
      [saved, compared] = [null, null];
      void page.load!().then(app.redraw);
      return true;
    },
  };
  return page;
}

/** Its maps as a small row of bars; the square root keeps poor maps visible beside a rich one. */
const bars = (r: HistoryRow) => {
  const most = Math.max(...r.bars, 1);
  return `<span class="tiny" aria-hidden="true">${r.bars.slice(-30).map((c) => `<i style="height:${Math.round(Math.sqrt(c / most) * 100)}%"></i>`).join("")}</span>`;
};

/** A saved session, where it can be renamed and deleted. */
export class Saved {
  private mode: "look" | "rename" | "delete" = "look";
  private detail: SessionDetail;

  constructor(
    private app: App,
    private view: SessionView,
    private gone: () => unknown,
  ) {
    this.detail = new SessionDetail(app, async () => (this.view = await app.call<SessionView>("get_session", { id: this.id })));
  }

  get id(): number {
    return this.view.id;
  }

  html(): string {
    const s = this.view;
    const tools = {
      look: `${button("back", "All sessions")}${button("rename", "Rename")}${button("delete", "Delete")}`,
      rename: `${button("save-name", "Save name", "forged")}${button("keep", "Cancel")}`,
      delete: `<span class="ask">Delete this session? This cannot be undone.</span>${button("delete-now", "Delete session", "forged")}${button("keep", "Keep")}`,
    }[this.mode];
    const name =
      this.mode === "rename"
        ? `<input class="rename" data-k="rename" maxlength="60" aria-label="Name of this session" placeholder="${esc(title({ ...s, name: null }))}" value="${esc(s.name ?? "")}">`
        : esc(title(s));
    const left = s.maps.at(-1)?.ended;
    const line = s.name || !left ? startedText(s.started) : `Until ${time(left)}`;
    return `${head(name, line, tools)}${this.detail.html(s)}`;
  }

  async act(what: string, b: HTMLElement): Promise<boolean> {
    const { id } = this.view;
    switch (what) {
      case "rename":
      case "delete":
        this.mode = what;
        break;
      case "keep":
        this.mode = "look";
        break;
      case "save-name": {
        const name = document.querySelector<HTMLInputElement>(".rename")!.value.trim();
        await this.app.call("rename_session", { id, name });
        this.view = { ...this.view, name: name || null };
        this.mode = "look";
        break;
      }
      case "delete-now":
        await this.app.call("delete_session", { id });
        await this.gone();
        return true;
      default:
        return this.detail.act(what, b);
    }
    this.app.redraw();
    const focus = { rename: ".rename", delete: '[data-do="keep"]', keep: '[data-do="rename"]', "save-name": '[data-do="rename"]' }[what];
    const next = document.querySelector<HTMLInputElement>(focus);
    next?.focus();
    if (what === "rename") next?.select();
    return true;
  }

  input(c: HTMLInputElement | HTMLSelectElement): void {
    if (c.dataset.in) this.detail.input(c);
  }

  /** Steps back out of renaming or deleting; `false` when there was nothing to leave. */
  escape(): boolean {
    if (this.mode === "look") return this.detail.escape();
    this.mode = "look";
    this.app.redraw();
    return true;
  }
}

interface Measure {
  label: string;
  of(n: Numbers): number | null;
  text(v: number | null, divine: number | null): string;
  /** Whether more or less of it is better; without it nothing is marked. */
  better?: "more" | "less";
}

const MEASURES: Measure[] = [
  { label: "Value", of: (n) => n.chaos, text: money, better: "more" },
  { label: "Cost of maps", of: (n) => n.cost, text: (v, d) => (v === null ? "–" : money(v, d)), better: "less" },
  { label: "Profit", of: profitOf, text: (v, d) => (v === null ? "–" : signed(v, d)), better: "more" },
  { label: "Value per hour", of: (n) => n.perHour, text: (v, d) => (v === null ? "–" : money(v, d)), better: "more" },
  { label: "Value per map", of: perMap, text: money, better: "more" },
  { label: "Average map", of: (n) => (n.maps ? n.seconds / n.maps : null), text: (v) => (v === null ? "–" : clock(v)), better: "less" },
  { label: "Time in maps", of: (n) => n.seconds, text: (v) => duration(v!) },
  { label: "Maps", of: (n) => n.maps, text: (v) => String(v) },
  { label: "Completed", of: (n) => n.completed, text: (v) => String(v) },
  { label: "Items", of: (n) => n.items, text: (v) => v!.toLocaleString("en-US") },
];

/** Two to four sessions side by side, oldest first. */
export function comparison(sessions: SessionView[]): string {
  const today = sessions.findLast((s) => s.divine)?.divine ?? null;
  const all = sessions.map((s) => {
    const k = today && s.divine ? today / s.divine : 1;
    const n = numbersOf(s);
    const g = growth(s.maps);
    return {
      name: title(s),
      started: s.started,
      split: splitOf(s.maps.flatMap((m) => m.drops)).map((v) => v * k),
      n: { ...n, chaos: n.chaos === null ? null : n.chaos * k, perHour: n.perHour === null ? null : n.perHour * k, cost: n.cost === null ? null : n.cost * k },
      line: { name: title(s), length: g.length, points: g.points.map((p) => ({ x: p.x, y: p.y * k })) },
    };
  });
  const row = (m: Measure) => {
    const values = all.map((a) => m.of(a.n));
    const known = values.filter((v): v is number => v !== null);
    const best = m.better && new Set(known).size > 1 ? Math[m.better === "more" ? "max" : "min"](...known) : null;
    const cell = (v: number | null, i: number) => {
      const than = i && v !== null && values[0] ? change(v, values[0]) : null;
      return `<td class="num${best !== null && v === best ? " top" : ""}">${m.text(v, today)}<small>${than ?? ""}</small></td>`;
    };
    return `<tr><th scope="row">${m.label}</th>${values.map(cell).join("")}</tr>`;
  };
  const most = Math.max(...all.flatMap((a) => a.split), 1);
  const cats = CATEGORIES.map((c, i) => ({ label: c.label, i })).filter(({ i }) => all.some((a) => a.split[i]! > 0));
  const key = `<ul class="key">${all.map((a, n) => `<li><i class="s${n}"></i>${esc(a.name)}</li>`).join("")}</ul>`;
  const groups = cats
    .map(({ label, i }) => `<div><b>${label}</b>${all.map((a, n) => `<span${tip(`${a.name}\n${label}: ${money(a.split[i]!, today)}`)}><i class="s${n}" style="width:${((a.split[i]! / most) * 100).toFixed(1)}%"></i><small>${money(a.split[i]!, today)}</small></span>`).join("")}</div>`)
    .join("");
  return `${head("Compare sessions", `Percentages are against the first one, ${esc(all[0]!.name)}. All values use the latest session's Divine Orb price.`, button("back", "All sessions"))}
    <div class="scroll page" data-k="compare"><table class="tbl versus"><thead><tr><th></th>${all.map((a, n) => `<th scope="col" class="num"><i class="s${n}"></i>${esc(a.name)}${sessions[n]!.name ? `<small>${when(a.started)}</small>` : ""}</th>`).join("")}</tr></thead><tbody>${MEASURES.filter((m) => all.some((a) => m.of(a.n) !== null)).map(row).join("")}</tbody></table>
    <div class="two">${part("Value over time in maps", `${key}${together(all.map((a) => a.line), today, "14rem")}`)}
    ${part("Value by category", cats.length ? `${key}<div class="groups">${groups}</div>` : `<p class="nothing">None of this loot has a price.</p>`)}</div></div>`;
}
