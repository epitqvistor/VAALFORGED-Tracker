import type { OverlayView, Tally } from "./api";
import { artUrl } from "./dom";
import { count } from "./format";

const KINDS = [["normal", "Normal"], ["magic", "Magic"], ["rare", "Rare"], ["unique", "Boss"]] as const;

/** What is dragged around when there is nothing to show yet. */
const SAMPLE: [Tally, Tally] = [{ kills: [214, 61, 12, 1], gold: 0 }, { kills: [1840, 502, 97, 8], gold: 0 }];

export const killed = (t: Tally) => t.kills.reduce((a, b) => a + b, 0);

/** Monsters by rarity, in the open map and in the whole session. */
export function killsHtml(view: OverlayView | null, moving: boolean): string {
  const [here, all] = view?.session.tally ? [view.inMap ? view.tally : null, view.session.tally] : moving ? SAMPLE : [null, null];
  if (!all) return "";
  const art = (name: string) => `<span class="face"><img src="${artUrl(`monster/${name}`)}" alt=""></span>`;
  const sum = (t: Tally | null, label: string) => `<div><b>${t ? count(killed(t)) : "–"}</b><small>${label}</small></div>`;
  const cells = (map: number | null, session: number) => `<td>${map === null ? "–" : count(map)}</td><td>${count(session)}</td>`;
  return `<div class="kills"><header>${sum(here, "this map")}${art("skull")}${sum(all, "session")}</header>
    <table><thead><tr><th>Killed</th><th>Map</th><th>Session</th></tr></thead>
    <tbody>${KINDS.map(([id, label], i) => `<tr class="r-${id}"><th>${art(id === "unique" ? "boss" : id)}${label}</th>${cells(here?.kills[i] ?? null, all.kills[i]!)}</tr>`).join("")}</tbody></table></div>`;
}
