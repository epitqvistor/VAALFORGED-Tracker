import type { OverlayView } from "./api";
import { icon, orb, rune } from "./dom";
import { clock, esc, money, plural, total } from "./format";

/** How long a pickup stays on screen, in milliseconds; the last part of it fades. */
const STAYS = 8000;
const FADES = 800;

/** What is dragged around when there is nothing to show yet. */
const SAMPLE: OverlayView = {
  inMap: true, mapName: "Dunes", rune: null, seconds: 462, ticking: false, chaos: 190, divine: null, maps: 8, recent: [],
};

/** `late` is how many seconds ago `view` was sent. */
export function overlayHtml(view: OverlayView | null, now: number, late: number, moving: boolean): string {
  const v = view ?? (moving ? SAMPLE : null);
  if (!v) return "";
  const worth = total(v.chaos, v.divine);
  const left = v.inMap
    ? `${clock(v.seconds + (v.ticking ? late : 0))}<small>Map ${v.maps}</small>`
    : `<span class="count">${plural(v.maps, "map")}</span>`;
  const feed = v.recent
    .filter((d) => now - d.t < STAYS)
    .map((d, i) => {
      const old = now - d.t >= STAYS - FADES;
      return `<div data-k="${d.t}-${esc(d.base)}" class="n${i}${old ? " old" : ""}">${icon(d, 30)}${d.count > 1 ? `${d.count} × ` : ""}${esc(d.name)} ${d.chaos === null ? "" : `<i>${money(d.chaos, v.divine)}</i>`}</div>`;
    });
  return `<div class="ov sc"><span class="t">${left}</span><span class="med">${rune(v.rune)}</span><span class="v">${worth.text}${orb(worth.orb)}</span></div>
    ${moving ? `<div class="move">Drag me, then press Done <button data-do="done">Done</button></div>` : `<div class="feed">${feed.join("")}</div>`}`;
}
