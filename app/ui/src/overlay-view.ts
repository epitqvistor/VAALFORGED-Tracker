import type { Drop, OverlayMode, OverlayParts, OverlayView } from "./api";
import { badge, icon, orb } from "./dom";
import { clock, count, esc, money, plural, total } from "./format";
import { categoryLabel } from "./kit";
import { killed } from "./kills-view";
import { gain, profitOf } from "./profit";

/** How long a pickup stays on screen, in milliseconds; the last part of it fades. */
const STAYS = 8000;
const FADES = 800;

/** How the player wants it. */
export interface Look {
  mode: OverlayMode;
  scale: number;
  parts: OverlayParts;
  valuableOnly: boolean;
  moving: boolean;
}

/** What is dragged around when there is nothing to show yet. */
const SAMPLE: OverlayView = {
  inMap: true, mapName: "Dunes", rune: null, seconds: 462, ticking: false, paused: false, chaos: 190, divine: null, cost: 24, tally: { kills: [214, 61, 12, 1], gold: 1860 }, maps: 8, recent: [], items: 14,
  split: [{ category: "currency", chaos: 120 }, { category: "scarab", chaos: 70 }], valuable: [],
  session: { seconds: 3900, chaos: 1240, perHour: 1145, cost: 210, tally: { kills: [1840, 502, 97, 8], gold: 14200 }, average: { chaos: 150, seconds: 490 }, items: 96, completed: 7 },
};

/** `late` is how many seconds ago `view` was sent. */
export function overlayHtml(view: OverlayView | null, now: number, late: number, look: Look): string {
  const v = view ?? (look.moving ? SAMPLE : null);
  if (!v) return "";
  const on = v.ticking ? late : 0;
  const worth = total(v.chaos, v.divine);
  const expanded = look.mode === "expanded";
  const session = `${clock(v.session.seconds + on)}`;
  const left = v.inMap
    ? `${clock(v.seconds + on)}<small>Map ${v.maps}${expanded ? "" : `, session ${session}`}</small>`
    : v.paused
      ? `<span class="count">Paused</span><small>${plural(v.maps, "map")} in ${session}</small>`
      : `<span class="count">${plural(v.maps, "map")}</span><small>${expanded ? "in this session" : `in ${session}`}</small>`;
  const right = `<span class="sum">${worth.text}${orb(worth.orb)}</span><small>${v.inMap ? (expanded ? (v.cost ? `cost ${money(v.cost, v.divine)}` : "in this map") : v.session.chaos === null ? "" : `session ${money(v.session.chaos, v.divine)}`) : "this session"}</small>`;
  return `<div class="ov"><span class="t">${left}</span><span class="med">${badge(v.mapName, v.rune)}</span><span class="v">${right}</span></div>
    ${tally(v, look.parts)}${look.moving ? moving(look) : look.parts.feed ? feed(v, now, look.valuableOnly) : ""}`;
}

/** Lights the band up for a pickup, more for a valuable one. Starts again when it is still lit. */
export function flash(root: HTMLElement, rich: boolean): void {
  root.classList.remove("lit", "rich");
  void root.offsetWidth;
  root.classList.add("lit");
  root.classList.toggle("rich", rich);
}

const cloth = (rows: string[]) => (rows.length ? `<div class="panel" data-k="panel">${rows.join("")}</div>` : "");

/** Under the band, in both modes: gold and kills. */
function tally(v: OverlayView, parts: OverlayParts): string {
  if (!parts.tally || !v.tally) return "";
  return cloth([`<div class="cats"><span>Gold <b>${count(v.tally.gold)}</b></span><span>Killed <b>${count(killed(v.tally))}</b></span></div>`]);
}

/** The expanded mode's panel, a window of its own: the session, this map against the others, what it gave. */
export function panelHtml(view: OverlayView | null, late: number, look: Look): string {
  const v = view ?? (look.moving ? SAMPLE : null);
  if (!v || look.mode !== "expanded") return "";
  const on = v.ticking ? late : 0;
  const { parts } = look;
  const { session: s, divine } = v;
  const rows: string[] = [];
  if (parts.session) {
    const cell = (label: string, text: string) => `<div><small>${label}</small>${text}</div>`;
    rows.push(`<div class="nums">${cell("Session", clock(s.seconds + on))}${cell("Value", money(s.chaos, divine))}${cell("Per hour", s.perHour === null ? `<i>after 10 min</i>` : money(s.perHour, divine))}${cell("Per map", s.average ? money(s.average.chaos, divine) : "–")}${s.cost === null ? cell("Items", s.items.toLocaleString("en-US")) : cell("Profit", gain(profitOf(s), divine))}</div>`);
  }
  if (parts.progress && v.inMap && s.average) {
    const bar = (label: string, now: number, mean: number, text: string) =>
      `<div class="${now > mean ? "over" : ""}"><small>${label}</small><span class="track"><i style="width:${(Math.min(1, now / (mean * 2 || 1)) * 100).toFixed(1)}%"></i></span><small>${text}</small></div>`;
    rows.push(`<div class="prog">${s.average.chaos === null ? "" : bar("Value", v.chaos ?? 0, s.average.chaos, `average ${money(s.average.chaos, divine)}`)}${bar("Time", v.seconds + on, s.average.seconds, `average ${clock(s.average.seconds)}`)}</div>`);
  }
  if (parts.loot && v.split.length) {
    rows.push(`<div class="cats">${v.split.slice(0, 3).map((p) => `<span>${categoryLabel(p.category)} <b>${money(p.chaos, divine)}</b></span>`).join("")}</div>`);
  }
  if (parts.drops && v.valuable.length) {
    rows.push(`<div class="dear">${v.valuable.map((d) => `<span data-k="${d.t}-${esc(d.base)}-${d.count}">${icon(d, 26)}<em>${esc(d.name)}</em><b>${money(d.chaos, divine)}</b></span>`).join("")}</div>`);
  }
  return cloth(rows);
}

function feed(v: OverlayView, now: number, valuableOnly: boolean): string {
  const seen = new Map<string, number>();
  const line = (d: Drop, i: number) => {
    const old = now - d.t >= STAYS - FADES;
    // Two of the same item in one moment are still two lines.
    const same = `${d.t}-${d.base}`;
    const n = seen.get(same) ?? 0;
    seen.set(same, n + 1);
    return `<div data-k="${esc(same)}-${n}" class="n${i}${old ? " old" : ""}">${icon(d, 30)}${d.count > 1 ? `${d.count} × ` : ""}${esc(d.name)} ${d.chaos === null ? "" : `<i>${money(d.chaos, v.divine)}</i>`}</div>`;
  };
  return `<div class="feed" data-k="feed">${(valuableOnly ? v.valuable : v.recent).filter((d) => now - d.t < STAYS).map(line).join("")}</div>`;
}

const moving = (look: Look) =>
  `<div class="move" data-k="move"><p>Drag me, then press Done</p><div><button data-do="mode">${look.mode === "compact" ? "Expand" : "Make compact"}</button><span><button data-do="smaller" aria-label="Smaller">−</button>${Math.round(look.scale * 100)}%<button data-do="larger" aria-label="Larger">+</button></span><button data-do="done" class="main">Done</button></div></div>`;
