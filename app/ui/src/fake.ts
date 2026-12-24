// For the tests: pieces of the shapes the program sends.
import { vi } from "vitest";
import session from "../../../fixtures/views/session.json";
import type { AppState, Drop, MapView, SessionView, Settings } from "./api";
import { Updates } from "./updates";
import type { App } from "./page";

export const view = session as unknown as SessionView;

export const drop = (name: string, count: number, chaos: number | null, more: Partial<Drop> = {}): Drop => ({
  t: 0, at: 0, base: name, name, icon: null, category: "currency", rarity: "normal", count, chaos, worth: chaos === null ? "unpriced" : "market", ...more,
});

export const map = (id: number, seconds: number, drops: Drop[], more: Partial<MapView> = {}): MapView => ({
  id, name: "Dunes", rune: null, started: 0, ended: 1, seconds, live: false, completed: true,
  chaos: drops.some((d) => d.chaos !== null) ? drops.reduce((sum, d) => sum + (d.chaos ?? 0), 0) : drops.length ? null : 0,
  cost: null, costs: [], opened: null, tally: null, drops, unpriced: { uniques: 0, rares: 0, other: 0 }, ...more,
});

export const settings: Settings = {
  folder: "D:/LocalExile", theme: "red", animations: true, overlay: true, overlayScale: 1, overlayPos: null, overlayMode: "compact", overlayOpacity: 1,
  overlayParts: { session: true, progress: true, loot: true, drops: true, tally: true, feed: true }, kills: true, killsPos: null, panelPos: null, overlayValuableOnly: false, valuableFrom: 20, currency: "auto", prices: "auto",
  autoStart: true, checkUpdates: true, countTaken: false, hidden: { categories: [], items: [] }, window: null, maximized: false,
};

/** A window around a page: what it asks for is answered from `answers`, and noted in `calls`. */
export function fakeApp(answers: Record<string, unknown> = {}, state: Partial<AppState> = {}) {
  const calls: [string, unknown][] = [];
  const app = {
    state: { setup: { kind: "ready" }, session: null, lastSaved: null, notice: null, stash: null, art: 1, noNewPrices: null, ...state } as AppState,
    settings,
    call: async (name: string, args?: unknown) => {
      calls.push([name, args]);
      return answers[name];
    },
    redraw: vi.fn(),
    updates: new Updates(async () => null as never, () => {}),
    go: vi.fn(async () => {}),
    open: vi.fn(async () => {}),
    change: vi.fn(),
  };
  return { app: app as unknown as App & typeof app, calls };
}

/** Draws a page where `document` finds it. */
export function shown(html: () => string): HTMLElement {
  document.body.innerHTML = html();
  return document.body;
}
