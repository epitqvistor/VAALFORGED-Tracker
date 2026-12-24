import type { HistoryRow, LootRow, LootView, PricesView, RunView } from "../api";
import { columns, spark } from "../charts";
import { change, esc, money, plural, when } from "../format";
import { amount, type Column, empty, head, itemName, part, resort, type Sort, splitOf, table, tip, value } from "../kit";
import { noPrices } from "../notices";
import type { App, Page } from "../page";
import { costList, gain, profitOf, spentOn } from "../profit";
import { carried, perMap, title } from "../sessions";
import { sessionValues } from "./loot";
import { sessionChoice, stillThere } from "./maps";
import { categoryShares } from "./session";

export function economyPage(app: App): Page {
  let loot: LootView | null = null;
  let prices: PricesView | null = null;
  let runs: RunView[] = [];
  let sessions: HistoryRow[] = [];
  let session = "";
  let sort: Sort = { key: "chaos", down: true };

  const fetchLoot = async () => {
    const want = session;
    const got = await app.call<LootView>("get_loot", { session: want ? Number(want) : null, map: null });
    if (session === want) loot = got;
  };

  return {
    async load() {
      [runs, sessions, prices] = await Promise.all([app.call<RunView[]>("get_runs"), sessionValues(app), app.call<PricesView | null>("get_prices")]);
      session = stillThere(runs, session);
      await fetchLoot();
    },
    html() {
      if (!loot) return "";
      const source = prices
        ? `${esc(prices.league)} Currency Exchange prices, ${when(prices.hour).replace("Today,", "today at").replace("Yesterday,", "yesterday at")}${prices.offers ? "; uniques and maps from poe.ninja" : ""}.${app.state.noNewPrices ? ` There are no newer ones: ${esc(app.state.noNewPrices)}.` : ""}`
        : esc(noPrices(app.state.noNewPrices));
      if (!loot.maps) return head("Economy", source) + empty("Nothing to add up yet", "The value of your loot is worked out here once you have picked something up.");
      const { divine } = loot;
      const sum = loot.market + loot.older;
      const priced = loot.rows.some((r) => r.chaos !== null);
      const perHour = priced && loot.seconds >= 600 ? (sum / loot.seconds) * 3600 : null;
      const orb = prices?.divine.map(([, v]) => v) ?? [];
      const cols: Column<LootRow>[] = [
        { key: "name", label: "Item", by: (r) => r.name, cell: itemName, cls: "wide" },
        { key: "count", label: "Quantity", num: true, by: (r) => r.count, cell: (r) => r.count.toLocaleString("en-US") },
        { key: "chaos", label: "Worth when found", num: true, by: (r) => r.chaos, cell: (r) => value(r.chaos, divine, r.worth) },
        { key: "unit", label: "Each then", num: true, by: (r) => r.unit, cell: (r) => money(r.unit, divine), cls: "soft c-each" },
        { key: "now", label: "Each now", num: true, by: (r) => r.now, cell: (r) => (r.now === null ? `<span class="none">No price</span>` : money(r.now, divine)) },
        { key: "move", label: "Change", num: true, by: (r) => (r.now !== null && r.unit ? r.now / r.unit : null), cell: (r) => (r.now !== null && r.unit ? moved(r.now, r.unit) : "") },
        { key: "trend", label: "Last hours", num: true, cell: (r) => (r.trend.length > 2 ? spark(r.trend) : ""), cls: "c-spark" },
      ];
      const dear = loot.rows.filter((r) => r.chaos !== null).sort((a, b) => b.chaos! - a.chaos!).slice(0, 40);
      const own = sessions.filter((s) => s.maps && s.chaos !== null).slice(-24);
      const bySession = (label: string, of: (s: HistoryRow) => number | null) => {
        const known = own.filter((s) => of(s) !== null);
        return part(label, known.length > 1
          ? columns({ items: known.map((s) => ({ key: s.id, v: of(s)!, on: String(s.id) === session, tip: `${title(s)}\n${money(of(s), divine)}` })), divine, height: "5rem", label })
          : `<p class="nothing">Shown from the second session on.</p>`);
      };
      const paid = carried([...runs].reverse(), prices).filter((r) => r.cost !== null && (!session || String(r.session) === session));
      const cost = paid.reduce((n, r) => n + r.cost!, 0);
      const left = paid.filter((r) => r.chaos !== null).reduce((n, r) => n + profitOf(r)!, 0);
      const spent = spentOn(paid);
      const maps = paid.length
        ? part("Cost of maps", `<p class="say"><b>${money(cost, divine)}</b> went into ${plural(paid.length, "map")}, <b>${money(cost / paid.length, divine)}</b> each. Their loot left <b>${gain(left, divine)}</b>.</p>
          <div class="two">${part("Put into the map device", costList(spent.filter((c) => !c.rolling).slice(0, 10), divine, "The device took nothing."))}${part("Used on the maps", costList(spent.filter((c) => c.rolling).slice(0, 10), divine, "No currency was used."))}</div>`, { key: "cost" })
        : "";
      const rate = orb.length
        ? `<p class="sum small">${Math.round(orb.at(-1)!).toLocaleString("en-US")}<small>Chaos Orbs each</small></p>${
            orb.length > 2
              ? `<div class="sparkbox">${spark(orb)}<span>${Math.round(Math.max(...orb))}</span><span>${Math.round(Math.min(...orb))}</span></div><p class="soft">${change(orb.at(-1)!, orb[0]!)} in ${plural(Math.round((prices!.hour - prices!.divine[0]![0]) / 3_600_000), "hour")}</p>`
              : ""
          }`
        : `<p class="nothing">No price known.</p>`;
      return `${head("Economy", source, sessionChoice(runs, session))}
        <div class="scroll page" data-k="economy"><div class="three-up">
          <div>${part(session ? "Value of this session" : "Value of all loot", `<p class="sum">${amount(priced ? sum : null, divine)}</p>
            <p class="say"><b>${money(priced ? sum / loot.maps : null, divine)}</b> per map${perHour === null ? "" : `, <b>${money(perHour, divine)}</b> per hour in maps`}</p>${sure(loot)}`, { key: "lead" })}</div>
          <div>${part("Loot by category", categoryShares(splitOf(loot.rows), divine, loot.rows))}</div>
          <div>${part("Divine Orb", rate)}</div></div>
        <div class="two">${bySession("Value per map by session", perMap)}${bySession("Value per hour by session", (s) => s.perHour)}</div>
        ${maps}${part("Dearest items, then and now", table({ id: "dear", columns: cols, rows: dear, sort, key: (r) => `${r.base}${r.name}${r.rarity}`, none: "Nothing you picked up has a price yet." }), { cls: "flat" })}</div>`;
    },
    act(what, b) {
      if (what !== "sort") return false;
      sort = resort(sort, b.dataset.id!, !!b.dataset.down);
      app.redraw();
      return true;
    },
    input(c) {
      if (c.dataset.in !== "session") return;
      session = c.value;
      return fetchLoot().then(app.redraw);
    },
  };
}

const moved = (now: number, then: number) => {
  const text = change(now, then)!;
  return /^.0%$/.test(text) ? `<span class="soft">0%</span>` : `<span class="${now > then ? "up" : "down"}">${text}</span>`;
};

/** The total by how sure it is, and what it leaves out. */
export function sure(l: LootView): string {
  const sum = l.market + l.older;
  const line = (cls: string, label: string, text: string, hint: string) => `<li class="${cls}"${tip(hint)}><i></i><span>${label}</span><b>${text}</b></li>`;
  return `<div class="sure">${sum ? `<div class="whole" aria-hidden="true"><i class="market" style="flex:${(l.market / sum).toFixed(4)}"></i>${l.older ? `<i class="older" style="flex:${(l.older / sum).toFixed(4)}"></i>` : ""}</div>` : ""}<ul>
    ${line("market", "Price of that time", money(l.market, l.divine), "The Currency Exchange or poe.ninja had a price from within three hours of when you picked these up")}
    ${line("older", "Estimated", money(l.older, l.divine), "Priced from another time or league, or from offers that differ a lot")}
    ${line("unpriced", "Traded, but no price known", plural(l.unpriced, "item"), "The exchange lists these but had no price. They add nothing to the total")}
    ${line("untraded", "No market price", plural(l.untraded, "item"), "Rares, gems and the like have no price source, nor has a unique whose name is not known. They add nothing to the total")}</ul></div>`;
}
