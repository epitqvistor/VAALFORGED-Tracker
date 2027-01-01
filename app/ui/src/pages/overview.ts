import type { HistoryRow, MapView, SessionView } from "../api";
import { columns, growth, pinsOf, timeline } from "../charts";
import { icon } from "../dom";
import { clock, esc, money, plural, time } from "../format";
import { amount, button, empty, itemName, part, splitOf, strip, value } from "../kit";
import type { App, Page } from "../page";
import { carried, numbersOf, pauseButton, rowOf, startedText, stats, title, trend } from "../sessions";
import { categoryShares, mapColumns } from "./session";

export function overviewPage(app: App): Page {
  let saved: HistoryRow[] = [];
  /** The last saved session, shown while none is running. */
  let last: SessionView | null = null;
  /** The question whether to reset is open. */
  let asking = false;
  return {
    async load() {
      saved = await app.call<HistoryRow[]>("get_history");
      const id = app.state.session ? null : app.state.lastSaved?.id;
      if (id === null || id === undefined) last = null;
      else if (last?.id !== id || last.name !== app.state.lastSaved?.name) last = await app.call<SessionView>("get_session", { id });
    },
    html() {
      const s = app.state.session ?? last;
      if (!s) {
        if (app.state.lastSaved) return "";
        return empty(
          "The ledger is empty",
          app.settings.autoStart ? "Open a map to begin your first session. Everything you pick up there is written down here." : "Start a session, then open a map. Everything you pick up there is written down here.",
          button("start", "Start session", "forged"),
        );
      }
      if (!s.maps.length) {
        if (s.paused) return empty("Paused", "Nothing counts until you resume the session.", pauseButton(s));
        const before = saved[0];
        const last = before && before.chaos !== null ? ` Your last session made ${money(before.chaos, before.divine)} in ${plural(before.maps, "map")}.` : "";
        return empty("Waiting for a map", `${startedText(s.started)}. Enter a map and its loot shows up here.${last}`, before ? button("open", "See the last one", "", ` data-k="${before.id}"`) : "");
      }
      return hero(s, asking) + strip(stats(numbersOf(s))) + body(s, saved, app.settings.valuableFrom);
    },
    async act(what, b) {
      if (what === "reset" || what === "keep") {
        asking = what === "reset";
        app.redraw();
        return true;
      }
      if (what === "reset-now") {
        asking = false;
        await app.call("reset_statistics");
        await this.load!();
        app.redraw();
        return true;
      }
      if (what !== "map") return false;
      // A saved one is looked through in the history.
      if (!app.state.session) return last && app.open(last.id);
      return app.go("session").then(() => document.querySelector<HTMLElement>(`.maps [data-k="${b.dataset.k}"]`)?.click());
    },
  };
}

function hero(s: SessionView, asking: boolean): string {
  const live = s.maps.find((m) => m.live);
  const state = !s.running
    ? `<p class="state">Last session, ${esc(s.name ?? title(s).toLowerCase())}</p>`
    : `<p class="state${s.paused ? "" : " on"}"><i></i>${s.paused ? "Paused, nothing counts" : live ? `In ${esc(live.name)}` : s.maps.length ? "Between maps" : "Waiting for a map"}<span>${startedText(s.started).toLowerCase()}</span></p>`;
  const best = s.best?.chaos
    ? `<div class="best-drop" data-k="best"><div class="halo">${icon(s.best)}</div><p><span>Best drop</span><b>${esc(s.best.name)}</b><i>${money(s.best.chaos / s.best.count, s.divine)}</i></p></div>`
    : "";
  const reset = button("reset", "Reset");
  const actions = asking
    ? `<span class="ask">Reset all statistics? Every session, map and drop goes back to zero.</span>${button("reset-now", "Reset all", "forged")}${button("keep", "Keep")}`
    : s.running ? (s.paused ? pauseButton(s) + button("session", "Open session") : button("session", "Open session", "forged") + pauseButton(s)) + reset : `${button("start", "Start session", "forged")}${button("open", "Look through it", "", ` data-k="${s.id}"`)}${reset}`;
  return `<header class="hero" data-k="hero"><div>${state}<h1 class="sum">${amount(s.chaos, s.divine)}</h1><div class="row">${actions}</div></div>${best}</header>`;
}

function body(s: SessionView, saved: HistoryRow[], from: number): string {
  const drops = s.maps.flatMap((m) => m.drops);
  const g = growth(s.maps);
  const dear = drops.filter((d) => (d.chaos ?? 0) >= from).sort((a, b) => b.t - a.t).slice(0, 6);
  const list = dear.length
    ? `<ol class="best">${dear.map((d) => `<li data-k="${d.t}-${esc(d.base)}">${itemName(d)}<small>${d.count > 1 ? `× ${d.count}` : ""}</small>${value(d.chaos, s.divine, d.worth)}<time>${time(d.t)}</time></li>`).join("")}</ol>`
    : `<p class="nothing">None worth ${money(from, null)} or more yet.</p>`;
  const priced = s.chaos !== null;
  return `<div class="board">
    <div class="main">
      ${part("Value over time", priced ? timeline({ ...g, divine: s.divine, height: "clamp(8.5rem, 20vh, 17rem)", pins: pinsOf(s.maps, 5), label: "Value over time in maps" }) : `<p class="nothing">None of this loot has a price yet.</p>`)}
      ${part("Value of each map", mapColumns(s, "clamp(5rem, 13vh, 9rem)", "map"))}
    </div>
    <div class="side">
      ${part("Latest valuable drops", list)}
      ${part("Loot by category", categoryShares(splitOf(drops), s.divine, drops))}
    </div>
    <div class="main">${recent(s, saved)}</div>
    <div class="side">${part("Recent activity", activity(s.maps, s, from))}</div></div>`;
}

/** The hourly value of the last sessions, and whether it goes up. */
function recent(s: SessionView, saved: HistoryRow[]): string {
  const rows = carried([...(s.running ? [rowOf(s)] : []), ...saved].filter((r) => r.perHour !== null).slice(0, 14)).reverse();
  if (rows.length < 2) return part("Value per hour by session", `<p class="nothing">Two sessions of at least 10 minutes are needed to compare them.</p>`);
  return part(
    "Value per hour by session",
    `<p class="say">${trend(rows)}</p>${columns({
      items: rows.map((r) => ({ key: r.id, v: r.perHour!, on: r.id === s.id, tip: `${title(r)}\n${money(r.perHour, r.divine)} per hour, ${plural(r.maps, "map")}`, ...(s.running && r.id === s.id ? {} : { action: "open" }) })),
      divine: rows.at(-1)!.divine, height: "7rem", label: "Value per hour by session",
    })}`,
  );
}

/** What happened last, newest first: maps entered and left, and what was worth telling. */
function activity(maps: readonly MapView[], s: SessionView, from: number): string {
  const all: { t: number; text: string; worth: string }[] = [];
  for (const m of maps.slice(-8)) {
    all.push({ t: m.started, text: `Entered <b>${esc(m.name)}</b>`, worth: "" });
    if (m.ended) all.push({ t: m.ended, text: `${m.completed ? "Completed" : "Left"} <b>${esc(m.name)}</b> after ${clock(m.seconds)}`, worth: money(m.chaos, s.divine) });
    for (const d of m.drops) {
      if ((d.chaos ?? 0) >= from) all.push({ t: d.t, text: `Picked up ${d.count > 1 ? `${d.count} × ` : ""}<b>${esc(d.name)}</b>`, worth: money(d.chaos, s.divine) });
    }
  }
  return `<ol class="log">${all.sort((a, b) => b.t - a.t).slice(0, 9).map((e, i) => `<li data-k="${e.t}-${i}"><time>${time(e.t)}</time><span>${e.text}</span><i class="worth">${e.worth}</i></li>`).join("")}</ol>`;
}
