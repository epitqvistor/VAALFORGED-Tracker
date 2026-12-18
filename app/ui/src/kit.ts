// The pieces every page is made of.
import type { Category, Drop, LootRow, Worth } from "./api";
import { icon, orb } from "./dom";
import { count, esc, money, total } from "./format";

export const CATEGORIES: readonly { id: Category; label: string; short?: string; art: string }[] = [
  { id: "currency", label: "Currency", art: "Art/2DItems/Currency/CurrencyRerollRare.dds" },
  { id: "scarab", label: "Scarabs", art: "Art/2DItems/Currency/Scarabs/SuperScarab1.dds" },
  { id: "card", label: "Divination cards", short: "Cards", art: "Art/2DItems/Divination/InventoryIcon.dds" },
  { id: "map", label: "Maps", art: "Art/2DItems/Maps/Atlas2Maps/New/MapNumbers16.dds+Art/2DItems/Maps/Atlas2Maps/New/Base25.dds" },
  { id: "fragment", label: "Fragments", art: "Art/2DItems/Maps/AtlasMaps/FragmentHydra.dds" },
  { id: "unique", label: "Uniques", art: "Art/2DItems/Belts/Belt3.dds" },
  { id: "rare", label: "Rares", art: "Art/2DItems/Rings/TopazRuby.dds" },
  { id: "other", label: "Other", art: "Art/2DItems/Armours/BodyArmours/BodyStr1A.dds" },
];
export const categoryLabel = (id: Category) => CATEGORIES.find((c) => c.id === id)!.label;

export const tip = (text: string) => ` data-tip="${esc(text)}"`;

export interface Stat {
  label: string;
  value: string;
  note?: string;
  tip?: string;
}

/** A row of numbers, set apart by thin rules. */
export const strip = (stats: Stat[]) =>
  `<dl class="strip">${stats
    .map((s) => `<div${s.tip ? tip(s.tip) : ""}><dt>${s.label}</dt><dd>${s.value}${s.note ? `<small>${s.note}</small>` : ""}</dd></div>`)
    .join("")}</dl>`;

/** The head of a page, over the painting. */
export const head = (title: string, line: string, tools = "") =>
  `<header class="head" data-k="head"><div><h1>${title}</h1><p>${line}</p></div>${tools ? `<div class="tools">${tools}</div>` : ""}</header>`;

/** A part of a page under a ruled title. */
export const part = (title: string, body: string, { tools = "", cls = "", key = title } = {}) =>
  `<section class="part ${cls}" data-k="${esc(key)}"><h2><span>${title}</span>${tools}</h2>${body}</section>`;

/** Nothing here yet, and what to do about it. */
export const empty = (title: string, text: string, action = "") =>
  `<div class="empty"><i aria-hidden="true"></i><h2>${title}</h2><p>${text}</p>${action}</div>`;

export const button = (what: string, label: string, cls = "", attrs = "") =>
  `<button class="btn ${cls}" data-do="${what}"${attrs}>${label}</button>`;

/** Choices of which one holds. */
export const tabs = (what: string, now: string, all: [id: string, label: string][], label: string) =>
  `<div class="tabs" role="group" aria-label="${label}">${all
    .map(([id, text]) => `<button data-do="${what}" data-id="${id}" aria-pressed="${id === now}">${text}</button>`)
    .join("")}</div>`;

export const search = (id: string, value: string, hint: string) =>
  `<label class="search"><svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="7" cy="7" r="4.6"/><path d="M10.5 10.5 14.5 14.5"/></svg><input type="search" data-in="${id}" value="${esc(value)}" placeholder="${hint}" aria-label="${hint}" spellcheck="false"></label>`;

export const select = (id: string, now: string, all: [value: string, label: string][], label: string) =>
  `<label class="select"><select data-in="${id}" aria-label="${label}">${all
    .map(([value, text]) => `<option value="${esc(value)}"${value === now ? " selected" : ""}>${esc(text)}</option>`)
    .join("")}</select></label>`;

export const toggle = (id: string, label: string, on: boolean) =>
  `<label class="check"><input type="checkbox" role="switch" data-in="${id}"${on ? " checked" : ""}><span>${label}</span></label>`;

const WORTH: Record<Worth, string> = {
  market: "Price of that time, from the Currency Exchange or poe.ninja",
  older: "Estimate: a price of another time or league, or from very different offers",
  unpriced: "The exchange trades this, but had no price for it",
  untraded: "No market price is known for this",
};

/** A value with how sure it is: an estimate carries a sign, and no price says why. */
export function value(chaos: number | null, divine: number | null, worth: Worth): string {
  if (chaos !== null) return worth === "older" ? `<span class="worth"${tip(WORTH.older)}><i>≈</i> ${money(chaos, divine)}</span>` : `<span class="worth">${money(chaos, divine)}</span>`;
  return `<span class="none"${tip(WORTH[worth])}>No price</span>`;
}

/** A large amount with its orb. */
export function amount(chaos: number | null, divine: number | null): string {
  const t = total(chaos, divine);
  return `<span class="amount${t.orb ? "" : " none"}">${t.text}${orb(t.orb)}</span>`;
}

export const itemName = (d: { icon: string | null; name: string; rarity: Drop["rarity"] }) =>
  `<span class="item r-${d.rarity}"><span class="pic">${d.icon ? icon(d) : ""}</span><b title="${esc(d.name)}">${esc(d.name)}</b></span>`;

// ---- tables

export interface Column<R> {
  key: string;
  label: string;
  num?: boolean;
  cell(row: R): string;
  /** What to sort by; without it the column cannot be sorted. Rows without a value come last either way. */
  by?(row: R): number | string | null;
  cls?: string;
  /** Which end a first click puts on top; numbers begin with the largest. */
  first?: "down";
}
export interface Sort {
  key: string;
  down: boolean;
}

export function sorted<R>(rows: readonly R[], columns: Column<R>[], sort: Sort): R[] {
  const by = columns.find((c) => c.key === sort.key)?.by;
  if (!by) return [...rows];
  const way = sort.down ? -1 : 1;
  return rows
    .map((row) => [by(row), row] as const)
    .sort(([a], [b]) => {
      if (a === null || b === null) return a === b ? 0 : a === null ? 1 : -1;
      return way * (typeof a === "string" ? a.localeCompare(String(b)) : a - Number(b));
    })
    .map(([, row]) => row);
}

/** The next order after a click on a column's head. */
export const resort = (sort: Sort, key: string, down: boolean): Sort =>
  sort.key === key ? { key, down: !sort.down } : { key, down };

export const PAGE = 120;

export function table<R>(o: {
  columns: Column<R>[];
  rows: readonly R[];
  sort?: Sort;
  key(row: R): string | number;
  /** The action of a row, and which one is chosen. */
  pick?: string;
  chosen?(row: R): boolean;
  cls?(row: R): string;
  limit?: number;
  none?: string;
  id: string;
}): string {
  const rows = o.sort ? sorted(o.rows, o.columns, o.sort) : o.rows;
  const limit = o.limit ?? PAGE;
  const th = (c: Column<R>) => {
    const on = o.sort?.key === c.key;
    const cls = `${c.num ? "num " : ""}${c.cls ?? ""}`;
    const label = c.by && o.sort ? `<button data-do="sort" data-id="${c.key}" data-down="${c.num || c.first ? 1 : ""}">${c.label}</button>` : c.label;
    return `<th scope="col" class="${cls}"${on ? ` aria-sort="${o.sort!.down ? "descending" : "ascending"}"` : ""}>${label}</th>`;
  };
  const tr = (r: R) => {
    const chosen = o.chosen?.(r);
    const act = o.pick ? ` data-do="${o.pick}" tabindex="0"${chosen === undefined ? "" : ` aria-selected="${chosen}"`}` : "";
    return `<tr data-k="${esc(String(o.key(r)))}"${act} class="${o.cls?.(r) ?? ""}">${o.columns
      .map((c) => `<td class="${c.num ? "num " : ""}${c.cls ?? ""}">${c.cell(r)}</td>`)
      .join("")}</tr>`;
  };
  const rest = rows.length - limit;
  return `<div class="scroll" data-k="${o.id}"><table class="tbl"><thead><tr>${o.columns.map(th).join("")}</tr></thead><tbody>${rows
    .slice(0, limit)
    .map(tr)
    .join("")}</tbody></table>${
    rest > 0 ? `<button class="more" data-do="more">Show more (${count(rest)} left)</button>` : ""
  }${rows.length ? "" : `<p class="nothing">${o.none ?? "Nothing matches."}</p>`}</div>`;
}

/** All of one kind of item, and how many of them had a price. */
export type Merged = Drop & { priced: number };

/** One entry per kind of item, dearest first, those without a price last. */
export function merged(drops: readonly Drop[]): Merged[] {
  const kinds = new Map<string, Merged>();
  for (const d of drops) {
    const id = `${d.base}\n${d.name}\n${d.rarity}`;
    const sum = kinds.get(id);
    if (!sum) kinds.set(id, { ...d, priced: d.chaos === null ? 0 : d.count });
    else {
      sum.count += d.count;
      sum.t = Math.max(sum.t, d.t);
      if (d.chaos !== null) {
        // One estimate among them makes the sum an estimate.
        const worth = sum.chaos !== null && sum.worth === "older" ? "older" : d.worth;
        [sum.chaos, sum.worth, sum.priced] = [(sum.chaos ?? 0) + d.chaos, worth, sum.priced + d.count];
      }
    }
  }
  return [...kinds.values()].sort((a, b) => (b.chaos ?? -1) - (a.chaos ?? -1));
}

/** Chaos by category, in the order of `CATEGORIES`. */
export function splitOf(drops: readonly (Drop | LootRow)[]): number[] {
  const sums = CATEGORIES.map(() => 0);
  for (const d of drops) sums[CATEGORIES.findIndex((c) => c.id === d.category)]! += d.chaos ?? 0;
  return sums;
}
