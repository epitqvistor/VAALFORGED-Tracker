import type { Drop, MapView } from "./api";

export interface Pin {
  x: number;
  y: number;
  size: number;
  drop: Drop;
}

/** The map's value over time as an SVG path, with the pickups worth showing on it. */
export function plotPath(map: MapView, w: number, h: number, top = 26): { path: string; pins: Pin[] } {
  const length = Math.max(map.seconds, 1);
  const worth = map.chaos || 1;
  const x = (at: number) => +((Math.min(at, length) / length) * w).toFixed(1);
  const y = (chaos: number) => +(h - (chaos / worth) * (h - top)).toFixed(1);
  let sum = 0;
  let path = `M0 ${h}`;
  const pins: Pin[] = [];
  for (const drop of map.drops) {
    if (drop.chaos === null) continue;
    path += `L${x(drop.at)} ${y(sum)}`;
    sum += drop.chaos;
    path += `L${x(drop.at)} ${y(sum)}`;
    if (drop.chaos >= 5) {
      pins.push({ x: x(drop.at), y: y(sum), size: drop.chaos >= 100 ? 58 : drop.chaos >= 20 ? 44 : 36, drop });
    }
  }
  return { path: `${path}L${w} ${y(sum)}`, pins: uncovered(pins) };
}

/** Leaves out pictures that would mostly hide behind a dearer one. */
function uncovered(pins: Pin[]): Pin[] {
  const kept: Pin[] = [];
  for (const p of [...pins].sort((a, b) => b.drop.chaos! - a.drop.chaos!)) {
    if (kept.every((k) => Math.hypot(k.x - p.x, k.y - p.y) > (k.size + p.size) * 0.35)) kept.push(p);
  }
  return pins.filter((p) => kept.includes(p));
}

/** Where to write the time under the plot, in seconds. */
export function ticks(seconds: number): number[] {
  const step = [120, 300, 600, 900, 1800].find((s) => seconds / s <= 8) ?? Math.ceil(seconds / 8 / 3600) * 3600;
  const marks: number[] = [];
  for (let t = step; t < seconds - 30; t += step) marks.push(t);
  return marks;
}
