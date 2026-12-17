// Charts as plain markup: shapes in SVG that stretch with the page, every letter in HTML so that it never does.
import type { Drop, MapView } from "./api";
import { icon } from "./dom";
import { clock, esc, inDivine, money, short } from "./format";
import { tip } from "./kit";

const W = 1000;
const H = 100;
const at = (part: number) => `${+(part * 100).toFixed(2)}%`;

/** Round steps from 0 to at most `max`, in chaos; about `n` of them. */
export function niceTicks(max: number, divine: number | null, n = 3): number[] {
  if (!(max > 0)) return [0];
  const unit = inDivine(max, divine) ? divine : 1;
  const rough = max / unit / n;
  const power = 10 ** Math.floor(Math.log10(rough));
  const step = [1, 2, 2.5, 5, 10].map((s) => s * power).find((s) => s >= rough * 0.999)!;
  const ticks: number[] = [];
  for (let v = 0; v <= (max / unit) * 1.001; v += step) ticks.push(v * unit);
  return ticks;
}

const grid = (ticks: number[], top: number, divine: number | null) =>
  ticks.map((t) => `<span class="y" style="bottom:${at(t / top)}"><i>${t === 0 ? "0" : short(t, divine)}</i></span>`).join("");

export interface Point {
  /** Seconds. */
  x: number;
  y: number;
}

/** Value over time: every pickup lifts the line at its moment. */
export function timeline(o: {
  points: Point[];
  length: number;
  divine: number | null;
  height: string;
  /** Pictures on the line. */
  pins?: { x: number; y: number; size: number; drop: Drop }[];
  /** Where one map ends and the next begins. */
  borders?: number[];
  label: string;
}): string {
  const length = Math.max(o.length, 1);
  const most = o.points.at(-1)?.y ?? 0;
  const top = (most || 1) * 1.12;
  const x = (s: number) => +((Math.min(s, length) / length) * W).toFixed(1);
  const y = (v: number) => +(H - (v / top) * H).toFixed(2);
  const few = thin(o.points, 320);
  let path = `M0 ${H}`;
  let last = 0;
  for (const p of few) {
    path += `H${x(p.x)}V${y(p.y)}`;
    last = p.y;
  }
  path += `H${W}`;
  const marks = ticks(length)
    .map((t) => `<span class="x" style="left:${at(t / length)}">${t >= 3600 ? `${+(t / 3600).toFixed(1)} h` : `${t / 60} min`}</span>`)
    .join("");
  // Forty places to ask what it was by then.
  const steps = 40;
  let i = 0;
  const hits = Array.from({ length: steps }, (_, n) => {
    const until = ((n + 1) / steps) * length;
    while (i < o.points.length && o.points[i]!.x <= until) i++;
    const v = i ? o.points[i - 1]!.y : 0;
    return `<b style="left:${at(n / steps)};width:${at(1 / steps)}"${tip(`${money(v, o.divine)}\nafter ${clock(until)}`)}></b>`;
  }).join("");
  const pins = (o.pins ?? [])
    .map((p, n) => `<span class="pin" data-k="p${n}" style="left:${at(p.x / length)};bottom:${at(p.y / top)}"${tip(`${p.drop.count > 1 ? `${p.drop.count} × ` : ""}${p.drop.name}\n${money(p.drop.chaos, o.divine)}`)}>${icon(p.drop, p.size)}</span>`)
    .join("");
  return `<figure class="chart" style="--h:${o.height}" role="img" aria-label="${esc(o.label)}: ${money(last, o.divine)}">
    <div class="field">${grid(niceTicks(most, o.divine), top, o.divine)}
      <svg viewBox="0 0 ${W} ${H}" preserveAspectRatio="none" aria-hidden="true">
        ${/* so many that they make a mesh say nothing */ (o.borders && o.borders.length <= 60 ? o.borders : []).map((b) => `<path class="border" d="M${x(b)} 0V${H}"/>`).join("")}
        <path class="area" d="${path}V${H}Z"/><path class="line" d="${path}"/></svg>
      <div class="hits">${hits}</div><div class="pins">${pins}</div></div>
    <div class="xs">${marks}</div></figure>`;
}

/** At most `n` points, the last of each stretch, so the line stays true where it was thinned. */
export function thin(points: Point[], n: number): Point[] {
  if (points.length <= n) return points;
  return Array.from({ length: n }, (_, i) => points[Math.ceil(((i + 1) * points.length) / n) - 1]!);
}

/** Where to write the time under a chart, in seconds. */
export function ticks(seconds: number): number[] {
  const step = [60, 120, 300, 600, 900, 1800].find((s) => seconds / s <= 7) ?? Math.ceil(seconds / 7 / 3600) * 3600;
  const marks: number[] = [];
  for (let t = step; t < seconds * 0.96; t += step) marks.push(t);
  return marks;
}

export interface Column {
  key: string | number;
  v: number;
  tip: string;
  label?: string;
  /** Lit: the chosen or running one. */
  on?: boolean;
  action?: string;
}

/** One column per map or session, with a dashed line at the average. */
export function columns(o: { items: Column[]; divine: number | null; height: string; mean?: number; label: string; format?: (v: number) => string }): string {
  const most = Math.max(...o.items.map((i) => i.v), 0);
  const top = (most || 1) * 1.08;
  const lines = o.format
    ? [0, most].map((t) => `<span class="y" style="bottom:${at(t / top)}"><i>${o.format!(t)}</i></span>`).join("")
    : grid(niceTicks(most, o.divine, 2), top, o.divine);
  const mean = o.mean && most ? `<span class="mean" style="bottom:${at(o.mean / top)}"><i>average</i></span>` : "";
  const bar = (i: Column) => {
    const inner = `<i style="height:${at(i.v / top)}"></i>`;
    const attrs = `data-k="${i.key}" class="${i.on ? "on" : ""}"${tip(i.tip)}`;
    return i.action ? `<button ${attrs} data-do="${i.action}" aria-label="${esc(i.tip.replace("\n", ", "))}">${inner}</button>` : `<span ${attrs}>${inner}</span>`;
  };
  const named = o.items.some((i) => i.label);
  return `<figure class="chart cols" style="--h:${o.height}" role="group" aria-label="${esc(o.label)}">
    <div class="field">${lines}${mean}<div class="bars${o.items.length > 60 ? " dense" : ""}">${o.items.map(bar).join("")}</div></div>
    ${named ? `<div class="names">${o.items.map((i) => `<span>${esc(i.label ?? "")}</span>`).join("")}</div>` : ""}</figure>`;
}

export interface Share {
  key: string;
  label: string;
  v: number;
  text: string;
  note?: string;
  art?: string;
  on?: boolean;
  tip?: string;
}

/** Parts of a whole, each named, so no colours have to be learned. With `action` each part is a filter. */
export function shares(parts: Share[], action?: string): string {
  const most = Math.max(...parts.map((p) => p.v), 0) || 1;
  return `<div class="shares">${parts
    .map((p) => {
      const body = `${p.art ? `<span class="pic">${icon({ icon: p.art, name: p.label })}</span>` : ""}<span class="name">${p.label}</span><span class="text">${p.text}</span><small>${p.note ?? ""}</small><span class="track"><i style="width:${at(p.v / most)}"></i></span>`;
      const attrs = `data-k="${p.key}"${p.tip ? tip(p.tip) : ""}`;
      return action ? `<button ${attrs} data-do="${action}" data-id="${p.key}" aria-pressed="${!!p.on}">${body}</button>` : `<div ${attrs}>${body}</div>`;
    })
    .join("")}</div>`;
}

/** A price's last hours, as small as a word. */
export function spark(values: number[]): string {
  if (values.length < 2) return "";
  const [low, high] = [Math.min(...values), Math.max(...values)];
  const span = high - low || 1;
  const path = values.map((v, i) => `${i ? "L" : "M"}${((i / (values.length - 1)) * 100).toFixed(1)} ${(22 - ((v - low) / span) * 20).toFixed(1)}`).join("");
  return `<svg class="spark" viewBox="0 0 100 24" preserveAspectRatio="none" aria-hidden="true"><path d="${path}"/></svg>`;
}

export interface Series {
  name: string;
  points: Point[];
  length: number;
}

/** Up to four sessions on one clock and one scale. */
export function together(series: Series[], divine: number | null, height: string): string {
  const length = Math.max(...series.map((s) => s.length), 1);
  const most = Math.max(...series.map((s) => s.points.at(-1)?.y ?? 0), 0);
  const top = (most || 1) * 1.08;
  const x = (s: number) => +((s / length) * W).toFixed(1);
  const y = (v: number) => +(H - (v / top) * H).toFixed(2);
  const lines = series.map((s, n) => {
    const path = `M0 ${H}${thin(s.points, 320).map((p) => `H${x(p.x)}V${y(p.y)}`).join("")}H${x(s.length)}`;
    return `<path class="line s${n}" d="${path}"/>`;
  });
  const steps = 40;
  const hits = Array.from({ length: steps }, (_, n) => {
    const until = ((n + 1) / steps) * length;
    const text = series.map((s) => `${s.name}: ${money(valueAt(s.points, until), divine)}`).join("\n");
    return `<b style="left:${at(n / steps)};width:${at(1 / steps)}"${tip(`After ${clock(until)} in maps\n${text}`)}></b>`;
  }).join("");
  const ends = series.map((s, n) => `<span class="end s${n}" style="left:${at(s.length / length)};bottom:${at((s.points.at(-1)?.y ?? 0) / top)}"></span>`).join("");
  const marks = ticks(length).map((t) => `<span class="x" style="left:${at(t / length)}">${t >= 3600 ? `${+(t / 3600).toFixed(1)} h` : `${t / 60} min`}</span>`).join("");
  return `<figure class="chart" style="--h:${height}" role="img" aria-label="Value over time in maps"><div class="field">${grid(niceTicks(most, divine), top, divine)}
    <svg viewBox="0 0 ${W} ${H}" preserveAspectRatio="none" aria-hidden="true">${lines.join("")}</svg>${ends}<div class="hits">${hits}</div></div><div class="xs">${marks}</div></figure>`;
}

const valueAt = (points: Point[], x: number) => points.findLast((p) => p.x <= x)?.y ?? 0;

/** The value of some maps one after another: seconds in maps, not on the clock on the wall. */
export function growth(maps: readonly MapView[]): { points: Point[]; length: number; borders: number[] } {
  const points: Point[] = [];
  const borders: number[] = [];
  let [from, sum] = [0, 0];
  for (const m of maps) {
    if (from) borders.push(from);
    for (const d of m.drops) {
      if (d.chaos === null) continue;
      sum += d.chaos;
      points.push({ x: from + Math.min(d.at, m.seconds), y: sum });
    }
    from += m.seconds;
  }
  return { points, length: from, borders };
}

/** Pictures of the dearest pickups on that line; of those that would cover each other the dearest stays. */
export function pinsOf(maps: readonly MapView[], least: number, most = 9) {
  const all: { x: number; y: number; size: number; drop: Drop }[] = [];
  let [from, sum] = [0, 0];
  for (const m of maps) {
    for (const drop of m.drops) {
      sum += drop.chaos ?? 0;
      if ((drop.chaos ?? 0) >= least) all.push({ x: from + Math.min(drop.at, m.seconds), y: sum, size: 0, drop });
    }
    from += m.seconds;
  }
  all.sort((a, b) => b.drop.chaos! - a.drop.chaos!);
  const [w, h] = [Math.max(from, 1) / 16, (sum || 1) / 4.5];
  const kept: typeof all = [];
  for (const p of all) {
    if (kept.length >= most) break;
    if (kept.every((k) => Math.hypot((k.x - p.x) / w, (k.y - p.y) / h) > 1)) kept.push({ ...p, size: kept.length < 2 ? 46 : 34 });
  }
  return kept.sort((a, b) => a.x - b.x);
}
