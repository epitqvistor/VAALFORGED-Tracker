import type { Drop, MapView, SessionView } from "./api";
import { icon, morph, orb, rune } from "./dom";
import { clock, esc, money, plural, total, when } from "./format";
import { plotPath, ticks } from "./plot";

const PLOT_WIDTH = 696;

export const title = (s: { name: string | null; started: number }) => s.name ?? when(s.started);

export const startedText = (t: number, now?: number) =>
  `Started ${when(t, now).replace("Today,", "at").replace("Yesterday", "yesterday")}`;

/** One entry per kind of item, dearest first, those without a price last. */
export function merged(drops: Drop[]): Drop[] {
  const kinds = new Map<string, Drop>();
  for (const d of drops) {
    const id = `${d.base}\n${d.name}`;
    const sum = kinds.get(id);
    if (!sum) kinds.set(id, { ...d });
    else {
      sum.count += d.count;
      if (d.chaos !== null) sum.chaos = (sum.chaos ?? 0) + d.chaos;
    }
  }
  return [...kinds.values()].sort((a, b) => (b.chaos ?? -1) - (a.chaos ?? -1));
}

export function unpricedText({ uniques, rares, other }: MapView["unpriced"]): string {
  const parts = [
    uniques && plural(uniques, "unique"),
    rares && plural(rares, "rare"),
    other && plural(other, "other item"),
  ].filter(Boolean);
  const last = parts.pop();
  return parts.length ? `${parts.join(", ")} and ${last}` : (last ?? "") || "";
}

/** The map worth the most; of equals, the first. */
export const dearest = (s: SessionView): number | null =>
  s.maps.reduce<MapView | null>((best, m) => (best && (best.chaos ?? 0) >= (m.chaos ?? 0) ? best : m), null)?.id ?? null;

function hero(s: SessionView, { actions = "", heading, asks }: Extras): string {
  const worth = total(s.chaos, s.divine);
  const name = s.running && !s.name ? startedText(s.started) : title(s);
  return `<section class="hero">
    ${heading ?? `<h1 title="${esc(name)}">${esc(name)}</h1>`}
    <div class="total sc${worth.orb ? "" : " none"}">${worth.text}${orb(worth.orb)}</div>
    ${
      asks
        ? `<p><b>${s.maps.length}</b> ${s.maps.length === 1 ? "map" : "maps"}</p><p class="ask">${asks}</p>`
        : s.maps.length
        ? `<p><b>${s.maps.length}</b> ${s.maps.length === 1 ? "map" : "maps"}, <b>${clock(s.seconds / s.maps.length)}</b> on average</p>
           <p>${s.chaos === null ? "" : s.perHour === null ? "Hourly value after 10 minutes in maps" : `<b>${money(s.perHour, s.divine)}</b> per hour in maps`}</p>`
        : `<p>No maps yet</p>`
    }
    <div class="acts">${actions}</div>
  </section>`;
}

function best(s: SessionView): string {
  if (!s.best?.chaos) return "";
  const each = s.best.chaos / s.best.count;
  return `<div class="best"><div class="halo">${icon(s.best)}</div></div>
    <div class="bestt"><span>Best drop</span><b class="sc">${esc(s.best.name)}</b><i>${money(each, s.divine)}</i></div>`;
}

function node(m: MapView, s: SessionView, chosen: boolean): string {
  const undone = !m.completed && !m.live;
  const hint = `${m.name}, ${clock(m.seconds)} in map${undone ? ", not completed" : ""}`;
  return `<button class="node${undone ? " undone" : ""}" data-k="${m.id}" data-do="map" aria-pressed="${chosen}" title="${esc(hint)}">
    <span class="med">${rune(m.rune)}</span><b>${esc(m.name)}</b>
    <span class="worth">${money(m.chaos, s.divine)}${m.live ? "<small>, now</small>" : ""}</span></button>`;
}

function plot(m: MapView, height: number): string {
  const ground = height - 28;
  const { path, pins } = plotPath(m, PLOT_WIDTH, ground);
  const pictures = pins.map(
    (p, i) => `<span class="pin" data-k="${i}" style="left:${(p.x / PLOT_WIDTH) * 100}%;top:${p.y}px">${icon(p.drop, p.size)}</span>`,
  );
  const marks = ticks(m.seconds).map((t) => `<span class="x" style="left:${(t / m.seconds) * 100}%">${t / 60} min</span>`);
  return `<div class="plot" style="height:${height}px">
    <svg viewBox="0 0 ${PLOT_WIDTH} ${height}" preserveAspectRatio="none" aria-hidden="true">
      <defs><linearGradient id="lava" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="rgb(var(--glow))" stop-opacity=".62"></stop><stop offset="1" stop-color="rgb(var(--glow))" stop-opacity=".03"></stop></linearGradient></defs>
      <path d="${path}L${PLOT_WIDTH} ${ground}Z" fill="url(#lava)"></path>
      <path d="${path}" fill="none" stroke="var(--val)" stroke-width="2.5" stroke-linejoin="round" vector-effect="non-scaling-stroke"></path>
      <path d="M0 ${ground}H${PLOT_WIDTH}" stroke="var(--rim)"></path>
    </svg><div class="pins">${pictures.join("")}</div><div class="marks">${marks.join("")}</div></div>`;
}

function tiles(m: MapView, s: SessionView, rows: number): string {
  // Without any prices every item is shown; otherwise the unpriced ones are only counted below.
  const all = merged(m.drops).filter((d) => d.chaos !== null || s.divine === null);
  const shown = all.slice(0, rows * 4);
  const tile = (d: Drop) => `<div class="tile${(d.chaos ?? 0) >= 50 ? " hot" : ""}" data-k="${esc(d.base + d.name)}" title="${esc(d.name)}">
    ${icon(d)}${d.count > 1 ? `<em>${d.count.toLocaleString("en-US")}</em>` : ""}<span class="worth">${d.chaos === null ? "" : money(d.chaos, s.divine)}</span></div>`;
  const rest = all.length - shown.length;
  const notes = [
    rest > 0 ? `${plural(rest, "more low-value item")}.` : "",
    unpricedText(m.unpriced) ? `No price: ${unpricedText(m.unpriced)}` : "",
  ].filter(Boolean);
  return `<div class="tiles">${shown.map(tile).join("")}${notes.length ? `<p class="np">${notes.join(" ")}</p>` : ""}</div>`;
}

interface Extras {
  /** The buttons under the numbers. */
  actions?: string;
  /** Takes the name's place, while it is being changed. */
  heading?: string;
  /** A question for the buttons, in place of the last line. */
  asks?: string;
}

/** Draws a running or saved session. */
export function renderSession(root: HTMLElement, s: SessionView, selectedMapId: number, extras: Extras = {}): void {
  const m = s.maps.find((x) => x.id === selectedMapId) ?? s.maps.at(-1);
  // The panel with the map gets what is left under the chain; a taller window shows a taller plot and more items.
  const room = Math.max(330, (root.clientHeight || 850) - 520);
  const rows = Math.floor((room - 30 - 50) / 112);
  const height = Math.min(420, room - 144);
  const detail = m
    ? `<section class="det"><div class="run">
        <h2 class="sc" title="${esc(m.name)}">${esc(m.name)}</h2>
        <p class="sub"><b>${clock(m.seconds)}</b> in map, <b>${money(m.chaos, s.divine)}</b></p>
        ${m.drops.length ? (m.chaos === null ? "" : plot(m, height)) : `<p class="np">Nothing picked up${m.live ? " yet" : ""}.</p>`}
      </div>${tiles(m, s, rows)}</section>`
    : `<section class="det"><p class="np">${s.running ? "Enter a map and its loot shows up here." : "Enter a map before ending a session and it shows up here."}</p></section>`;
  morph(
    root,
    `${hero(s, extras)}${best(s)}
    <nav class="chain" data-k="chain" aria-label="Maps in this session">${s.maps.map((x) => node(x, s, x === m)).join("")}</nav>${detail}`,
  );
}
