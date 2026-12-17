// What maps cost, what is left of their loot, and which kind of map leaves the most.
import type { Cost, OpenedView, RunView } from "./api";
import { esc, money, plural, signed } from "./format";
import { itemName, tip, value } from "./kit";

/** `null` unless both sides are known. */
export const profitOf = (m: { chaos: number | null; cost: number | null }) => (m.chaos === null || m.cost === null ? null : m.chaos - m.cost);

/** A gain or a loss, with its sign and its colour. */
export const gain = (chaos: number | null, divine: number | null) =>
  chaos === null ? `<span class="none"${tip(UNKNOWN)}>–</span>` : `<span class="${chaos < 0 ? "down" : "up"}">${signed(chaos, divine)}</span>`;

export const UNKNOWN = "The cost is written down for maps you open yourself, with version 0.3.0 of the mod or newer";
export const COST = "Scarabs, fragments and whatever else went into the map device, and the currency used on the maps, at the prices of that time. Maps themselves have no price on the exchange, so they are left out";
export const PROFIT = "The value of the loot without the cost of the maps";

const average = (values: readonly number[]) => (values.length ? values.reduce((a, b) => a + b, 0) / values.length : null);
/** Over those whose number is known; `null` when none is. */
export const mean = <T>(all: readonly T[], of: (x: T) => number | null) => average(all.map(of).filter((v): v is number => v !== null));

/** One entry per kind of item and use, dearest first, those without a price last. */
export function spentOn(maps: readonly { costs: readonly Cost[] }[]): Cost[] {
  const kinds = new Map<string, Cost>();
  for (const c of maps.flatMap((m) => m.costs)) {
    const id = `${c.base}\n${c.rolling}`;
    const sum = kinds.get(id);
    if (!sum) kinds.set(id, { ...c });
    else {
      sum.count += c.count;
      if (c.chaos !== null) [sum.worth, sum.chaos] = [sum.chaos !== null && sum.worth === "older" ? "older" : c.worth, (sum.chaos ?? 0) + c.chaos];
    }
  }
  return [...kinds.values()].sort((a, b) => (b.chaos ?? -1) - (a.chaos ?? -1) || b.count - a.count);
}

export const costList = (costs: readonly Cost[], divine: number | null, none: string) =>
  costs.length
    ? `<ol class="best">${costs.map((c) => `<li data-k="${esc(c.base)}-${c.rolling}">${itemName({ ...c, rarity: "normal" })}<small>× ${c.count.toLocaleString("en-US")}</small>${value(c.chaos, divine, c.worth)}</li>`).join("")}</ol>`
    : `<p class="nothing">${none}</p>`;

const RARITY = { normal: "Normal", magic: "Magic", rare: "Rare", unique: "Unique" } as const;
const quality = (o: OpenedView) => (o.map?.quality ? `${o.map.quality}% quality${o.map.qualityOf ? ` (${o.map.qualityOf.toLowerCase()})` : ""}` : "");

/** "Rare Map (Tier 16), 20% quality (pack size), corrupted" */
export const kindOfMap = (o: OpenedView) =>
  o.map ? [`${RARITY[o.map.rarity]} ${o.map.name}`, quality(o), o.map.corrupted ? "corrupted" : ""].filter(Boolean).join(", ") : "Opened with fragments alone";

// ---- which maps pay best

export const WAYS = [
  ["mods", "Modifier"], ["quantity", "Item quantity"], ["rarity", "Item rarity"], ["pack", "Pack size"],
  ["quality", "Quality"], ["kind", "Kind of map"], ["extras", "Scarab or fragment"],
] as const;
export type Way = (typeof WAYS)[number][0];

const band = (v: number, width: number) => {
  const from = Math.floor(v / width) * width;
  return { key: from, label: `${from} to ${from + width - 1}%` };
};
const named = (label: string) => ({ key: label, label });

/** The groups a map belongs to; a map has many modifiers but one quantity. */
function groupsOf(r: RunView, way: Way): { key: string | number; label: string }[] {
  const o = r.opened!;
  switch (way) {
    // Tiers of a modifier differ in their numbers alone.
    case "mods": return [...new Set(o.mods.map((m) => m.replace(/\d+(\.\d+)?/g, "#")))].map(named);
    case "quantity": return [band(o.quantity, 20)];
    case "rarity": return [band(o.itemRarity, 20)];
    case "pack": return [band(o.packSize, 10)];
    case "quality": return o.map ? [named(quality(o) || "No quality")] : [];
    case "kind": return [named(o.map ? `${RARITY[o.map.rarity]} ${o.map.name}${o.map.corrupted ? ", corrupted" : ""}` : "Fragments alone")];
    case "extras": {
      const put = r.costs.filter((c) => !c.rolling && !c.base.startsWith("Metadata/Items/Maps/"));
      return put.length ? [...new Set(put.map((c) => c.name))].map(named) : [named("Nothing added")];
    }
  }
}

/** Below this many maps on either side, a difference says little. */
export const ENOUGH = 5;

/** How far an average may lie from the truth by luck alone, squared. */
const doubt = (values: readonly number[]) => {
  const n = values.length;
  const middle = average(values)!;
  return n < 2 ? Infinity : values.reduce((a, v) => a + (v - middle) ** 2, 0) / (n - 1) / n;
};

export interface Group {
  key: string | number;
  label: string;
  runs: number;
  seconds: number;
  cost: number;
  chaos: number;
  profit: number;
  perHour: number | null;
  /** Profit per run beside that of all other maps; `null` when there are none. */
  ahead: number | null;
  /** More than the luck of single drops would make of it. */
  sure: boolean;
}

/** Maps that can be compared: finished, opened by the player, with a value. */
export const comparable = (runs: readonly RunView[]) => runs.filter((r) => r.opened && !r.live && profitOf(r) !== null);

export function groups(runs: readonly RunView[], way: Way): Group[] {
  const all = comparable(runs);
  const found = new Map<string | number, { label: string; runs: RunView[] }>();
  for (const r of all) {
    for (const g of groupsOf(r, way)) {
      const own = found.get(g.key);
      if (own) own.runs.push(r);
      else found.set(g.key, { label: g.label, runs: [r] });
    }
  }
  return [...found].map(([key, { label, runs: own }]) => {
    const n = own.length;
    const sum = (of: (r: RunView) => number) => own.reduce((a, r) => a + of(r), 0);
    const [profit, seconds] = [sum((r) => profitOf(r)!), sum((r) => r.seconds)];
    const mine = new Set(own);
    const [here, rest] = [own.map((r) => profitOf(r)!), all.filter((r) => !mine.has(r)).map((r) => profitOf(r)!)];
    const ahead = rest.length ? profit / n - average(rest)! : null;
    return {
      key, label, runs: n, seconds: seconds / n, cost: sum((r) => r.cost!) / n, chaos: sum((r) => r.chaos!) / n, profit: profit / n,
      perHour: seconds < 600 ? null : (profit / seconds) * 3600,
      ahead,
      sure: ahead !== null && n >= ENOUGH && rest.length >= ENOUGH && Math.abs(ahead) > 2 * Math.sqrt(doubt(here) + doubt(rest)),
    };
  });
}

/** The clearest difference in words; nothing while there are too few maps. */
export function finding(all: readonly Group[], divine: number | null): string {
  const sure = all.filter((g) => g.sure && g.ahead !== null);
  if (!sure.length) return "No clear difference yet. Single drops swing the numbers a lot, so what is marked with ? may be chance: run more maps.";
  const best = sure.reduce((a, g) => (g.ahead! > a.ahead! ? g : a));
  return best.ahead! > 0 ? `<b>${esc(best.label)}</b>: ${plural(best.runs, "run")} left <b>${money(best.ahead!, divine)}</b> more each than the other maps.` : "Nothing here clearly did better than the other maps.";
}
