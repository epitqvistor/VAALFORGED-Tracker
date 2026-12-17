// The shapes tracker-core/src/views.rs and src-tauri/src/state.rs send.

export interface Drop {
  t: number;
  /** Seconds into the map. */
  at: number;
  base: string;
  name: string;
  icon: string | null;
  count: number;
  /** For all of them. */
  chaos: number | null;
}

/** `chaos` is null when there is loot and none of it has a price; the same in the other views. */
export interface MapView {
  id: number;
  name: string;
  rune: string | null;
  seconds: number;
  live: boolean;
  completed: boolean;
  chaos: number | null;
  drops: Drop[];
  unpriced: { uniques: number; rares: number; other: number };
}

export interface SessionView {
  id: number;
  name: string | null;
  started: number;
  running: boolean;
  chaos: number | null;
  divine: number | null;
  seconds: number;
  perHour: number | null;
  best: Drop | null;
  asksAbout: { hoursAgo: number } | null;
  maps: MapView[];
}

export interface HistoryRow {
  id: number;
  name: string | null;
  started: number;
  maps: number;
  seconds: number;
  chaos: number | null;
  divine: number | null;
  perHour: number | null;
  best: Drop | null;
  bars: number[];
}

export interface OverlayView {
  inMap: boolean;
  mapName: string | null;
  rune: string | null;
  seconds: number;
  ticking: boolean;
  chaos: number | null;
  divine: number | null;
  maps: number;
  recent: Drop[];
}

export type Setup = { kind: "needsFolder" } | { kind: "ready" } | { kind: "failed"; text: string };
export type Notice = { kind: "modNotRunning" } | { kind: "noPrices" } | { kind: "problem"; text: string };

export interface AppState {
  setup: Setup;
  session: SessionView | null;
  lastSaved: HistoryRow | null;
  notice: Notice | null;
  /** Goes up when the pictures must be fetched again. */
  art: number;
}

export type Theme = "red" | "stars";
export type FolderCheck = "ok" | "missingClientDb" | "missingClient";

export interface Settings {
  folder: string | null;
  theme: Theme;
  animations: boolean;
  overlay: boolean;
  overlayScale: number;
  overlayPos: [number, number] | null;
  window: { x: number; y: number; w: number; h: number } | null;
  maximized: boolean;
}
