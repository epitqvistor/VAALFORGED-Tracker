// What every page says about a session in the same words.
import type { Cost, HistoryRow, MapView, PricesView, SessionView } from "./api";
import { change, clock, money, plural, when } from "./format";
import { button, splitOf, type Stat, tip } from "./kit";
import { COST, gain, PROFIT, profitOf } from "./profit";

export const title = (s: { name: string | null; started: number }) => s.name ?? when(s.started);

export const startedText = (t: number, now?: number) =>
  `Started ${when(t, now).replace("Today,", "at").replace("Yesterday", "yesterday")}`;

/** Stops or goes on with the running session. */
export const pauseButton = (s: SessionView) =>
  s.paused
    ? button("resume", "Resume", "forged")
    : button("pause", "Pause", "", tip("Nothing counts until you resume: no time, no maps, no loot"));

/** A clock that goes on by itself while the map is open: it carries the moment it began, and `main.ts` moves it. */
export const ticking = (seconds: number, live: boolean) =>
  live ? `<span data-live="${Math.round(Date.now() - seconds * 1000)}">${clock(seconds)}</span>` : clock(seconds);

export interface Numbers {
  seconds: number;
  maps: number;
  completed: number;
  items: number;
  chaos: number | null;
  divine: number | null;
  perHour: number | null;
  cost: number | null;
  costed: number;
  live: boolean;
}

export const numbersOf = (s: SessionView): Numbers => ({
  seconds: s.seconds,
  maps: s.maps.length,
  completed: s.maps.filter((m) => m.completed).length,
  items: s.maps.reduce((n, m) => n + m.drops.length, 0),
  chaos: s.chaos,
  divine: s.divine,
  perHour: s.perHour,
  cost: s.cost,
  costed: s.maps.filter((m) => m.cost !== null).length,
  live: s.maps.some((m) => m.live),
});

/** The running session as a row among the saved ones. */
export const rowOf = (s: SessionView): HistoryRow => {
  const { live: _, ...n } = numbersOf(s);
  return { ...n, id: s.id, name: s.name, started: s.started, ended: Date.now(), best: s.best, bars: s.maps.map((m) => m.chaos ?? 0), split: splitOf(s.maps.flatMap((m) => m.drops)) };
};

export const perMap = (n: { chaos: number | null; maps: number }) => (n.chaos === null || !n.maps ? null : n.chaos / n.maps);

export const COMPLETED = "Completed: the server counted the map as finished, usually when its boss died";
export const HOURLY = "Value per hour of time in maps. Shown after 10 minutes, so that one early drop does not make it absurd";
export const PICKUPS = "Pickups in maps; a stack counts once";

/** Said wherever a cost leaves maps out, or the profit would look better than it is. */
const missing = (n: Numbers) => (n.costed < n.maps ? `.\nThe cost of ${plural(n.maps - n.costed, "map")} is not known and counts as nothing` : "");

export function stats(n: Numbers): Stat[] {
  return [
    { label: "Time in maps", value: ticking(n.seconds, n.live), tip: "Time spent inside maps, without the hideout" },
    { label: "Maps", value: String(n.maps), note: `${n.completed} completed`, tip: COMPLETED },
    { label: "Per map", value: n.maps ? money(perMap(n), n.divine) : "–" },
    { label: "Per hour", value: n.perHour === null ? "" : money(n.perHour, n.divine), note: n.perHour === null ? "after 10 min" : "", tip: HOURLY },
    ...(n.cost === null
      ? [
          { label: "Average map", value: n.maps ? clock(n.seconds / n.maps) : "–" },
          { label: "Items", value: n.items.toLocaleString("en-US"), tip: PICKUPS },
        ]
      : [
          { label: "Cost of maps", value: money(n.cost, n.divine), note: n.costed < n.maps ? `of ${n.costed} in ${n.maps}` : "", tip: COST + missing(n) },
          { label: "Profit", value: gain(profitOf(n), n.divine), tip: PROFIT + missing(n) },
        ]),
  ];
}

/** The map worth the most; of equals, the first. */
export const dearest = (maps: readonly MapView[]): MapView | null =>
  maps.reduce<MapView | null>((best, m) => (best && (best.chaos ?? 0) >= (m.chaos ?? 0) ? best : m), null);

export const done = (m: { completed: boolean; live: boolean }) =>
  m.live ? `<em class="now">now</em>` : m.completed ? `<span class="done"${tip(COMPLETED)}>◆</span>` : "";

/**
 * Sessions of different days on one scale: an hour with a dear Divine Orb and one with a cheap one
 * are compared by what they were worth in Divine Orbs, written at today's price, else at that of the newest row.
 * Newest first.
 */
export function carried<R extends { chaos: number | null; divine: number | null }>(rows: readonly R[], now: PricesView | null = null): R[] {
  const today = now?.divine.at(-1)?.[1] ?? rows.find((r) => r.divine)?.divine ?? null;
  return rows.map((r) => {
    const k = today && r.divine ? today / r.divine : 1;
    const scaled: Record<string, unknown> = { ...r, divine: today };
    for (const key of ["chaos", "perHour", "cost"]) if (typeof scaled[key] === "number") scaled[key] = (scaled[key] as number) * k;
    for (const key of ["bars", "split"]) if (scaled[key]) scaled[key] = (scaled[key] as number[]).map((v) => v * k);
    if (scaled.costs) scaled.costs = (scaled.costs as Cost[]).map((c) => ({ ...c, chaos: c.chaos === null ? null : c.chaos * k }));
    return scaled as R;
  });
}

/** Oldest first. The later half against the earlier one, in a sentence; three sessions of each at most. */
export function trend(rows: readonly { perHour: number | null }[]): string {
  const all = rows.map((r) => r.perHour).filter((v): v is number => v !== null);
  if (all.length < 2) return "";
  const n = Math.min(3, Math.floor(all.length / 2));
  const mean = (v: number[]) => v.reduce((a, b) => a + b, 0) / v.length;
  const [before, after] = [mean(all.slice(-2 * n, -n)), mean(all.slice(-n))];
  const by = change(after, before);
  const [late, early] = n === 1 ? ["The last session", "the one before"] : [`The last ${n} sessions`, `the ${n} before`];
  if (!by) return "";
  if (Math.abs(after / before - 1) < 0.05) return `${late} earned about as much per hour as ${early}.`;
  return `${late} earned <b>${by.replace(/^[+−]/, "")} ${after > before ? "more" : "less"}</b> per hour than ${early}.`;
}
