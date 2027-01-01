// The shapes tracker-core/src/views.rs and src-tauri/src/desk.rs send.

export type Category = "currency" | "scarab" | "card" | "map" | "fragment" | "unique" | "rare" | "other";
export type Rarity = "normal" | "magic" | "rare" | "unique";
/** `older`: an estimate, from another time or league or from very different offers. `unpriced`: traded, but without a price. `untraded`: no source. */
export type Worth = "market" | "older" | "unpriced" | "untraded";

export interface Drop {
  t: number;
  /** Seconds into the map. */
  at: number;
  base: string;
  name: string;
  icon: string | null;
  category: Category;
  rarity: Rarity;
  count: number;
  /** For all of them. */
  chaos: number | null;
  worth: Worth;
}

/** Killed monsters (normal, magic, rare, unique) and the gold that came in. */
export interface Tally {
  kills: [number, number, number, number];
  gold: number;
}

/** `chaos` is null when there is loot and none of it has a price; the same in the other views. */
export interface MapView {
  id: number;
  name: string;
  rune: string | null;
  started: number;
  /** When the player left it last; null while inside. */
  ended: number | null;
  seconds: number;
  live: boolean;
  completed: boolean;
  chaos: number | null;
  /** Null when the opening was not seen; what has no price is left out. */
  cost: number | null;
  costs: Cost[];
  opened: OpenedView | null;
  /** Null when the mod did not count yet; the same in the other views. */
  tally: Tally | null;
  drops: Drop[];
  unpriced: { uniques: number; rares: number; other: number };
}

/** Some of what went into a map. */
export interface Cost {
  base: string;
  name: string;
  icon: string | null;
  category: Category;
  count: number;
  /** For all of them. */
  chaos: number | null;
  worth: Worth;
  /** Used on the map, not put into the map device. */
  rolling: boolean;
}

/** What a map was like when it was opened. */
export interface OpenedView {
  quantity: number;
  itemRarity: number;
  packSize: number;
  /** Null when fragments alone opened it. */
  map: { name: string; rarity: Rarity; quality: number; qualityOf: string | null; corrupted: boolean } | null;
  mods: string[];
}

export interface SessionView {
  id: number;
  name: string | null;
  started: number;
  running: boolean;
  /** Running, but nothing counts until the player goes on. */
  paused: boolean;
  chaos: number | null;
  divine: number | null;
  seconds: number;
  perHour: number | null;
  /** Null when it is not known of any map. */
  cost: number | null;
  tally: Tally | null;
  best: Drop | null;
  asksAbout: { hoursAgo: number } | null;
  maps: MapView[];
}

export interface HistoryRow {
  id: number;
  name: string | null;
  started: number;
  ended: number;
  maps: number;
  completed: number;
  /** Pickups; a stack counts once. */
  items: number;
  seconds: number;
  chaos: number | null;
  divine: number | null;
  perHour: number | null;
  cost: number | null;
  /** Of how many maps the cost is known. */
  costed: number;
  best: Drop | null;
  bars: number[];
  /** Chaos by category, in the order of `CATEGORIES`. */
  split: number[];
}

export interface OverlayView {
  inMap: boolean;
  mapName: string | null;
  rune: string | null;
  seconds: number;
  ticking: boolean;
  paused: boolean;
  chaos: number | null;
  divine: number | null;
  /** Of the open map, else of the session. */
  cost: number | null;
  /** Of the open map, else of the session. */
  tally: Tally | null;
  maps: number;
  recent: Drop[];
  items: number;
  split: { category: Category; chaos: number }[];
  valuable: Drop[];
  session: {
    seconds: number;
    chaos: number | null;
    perHour: number | null;
    cost: number | null;
    tally: Tally | null;
    /** Of the maps left behind; no value when nothing in them has a price. */
    average: { chaos: number | null; seconds: number } | null;
    items: number;
    completed: number;
  };
}

/** One map of any session. */
export interface RunView {
  id: number;
  session: number;
  sessionName: string | null;
  sessionStarted: number;
  name: string;
  rune: string | null;
  started: number;
  seconds: number;
  live: boolean;
  completed: boolean;
  chaos: number | null;
  divine: number | null;
  cost: number | null;
  costs: Cost[];
  opened: OpenedView | null;
  items: number;
  best: Drop | null;
}

export interface LootRow {
  base: string;
  name: string;
  icon: string | null;
  category: Category;
  rarity: Rarity;
  count: number;
  picks: number;
  maps: number;
  chaos: number | null;
  unit: number | null;
  worth: Worth;
  now: number | null;
  trend: number[];
  last: number;
}

export interface LootView {
  rows: LootRow[];
  divine: number | null;
  market: number;
  older: number;
  unpriced: number;
  untraded: number;
  seconds: number;
  maps: number;
}

export interface Find {
  session: number;
  sessionName: string | null;
  sessionStarted: number;
  map: string;
  t: number;
  count: number;
  chaos: number | null;
  divine: number | null;
  worth: Worth;
}

export interface PricesView {
  league: string;
  hour: number;
  /** When poe.ninja was asked for the rest; null before the first time. */
  offers: number | null;
  divine: [number, number][];
  /** The leagues there are prices of, the current one first. */
  leagues: string[];
}

export interface Storage {
  dir: string;
  size: number;
  sessions: number;
  maps: number;
  pickups: number;
}

export type Setup = { kind: "needsFolder" } | { kind: "ready" } | { kind: "failed"; text: string };
export type Notice = { kind: "modNotRunning" } | { kind: "noPrices" } | { kind: "problem"; text: string };

export interface AppState {
  setup: Setup;
  session: SessionView | null;
  lastSaved: HistoryRow | null;
  /** Changes with every look into the stash; null before the first. */
  stash: number | null;
  notice: Notice | null;
  /** Goes up when the pictures must be fetched again. */
  art: number;
  /** Why the Currency Exchange's prices could not be renewed. */
  noNewPrices: string | null;
}

/** One account's stash in one league, at the prices of now; in the order the mod saw the tabs. */
export interface StashView {
  id: string;
  league: string;
  /** When the mod read it in the game. */
  t: number;
  divine: number | null;
  tabs: StashTab[];
}

export interface StashTab {
  index: number;
  name: string;
  kind: string;
  folder: string | null;
  /** RRGGBB */
  colour: string;
  rows: StashRow[];
}

export interface StashRow {
  base: string;
  name: string;
  icon: string | null;
  category: Category;
  rarity: Rarity;
  count: number;
  unit: number | null;
  chaos: number | null;
  worth: Worth;
}

export type Theme = "red" | "stars" | "abyss" | "breach" | "maven" | "delirium";
export type OverlayMode = "compact" | "expanded";
export type Currency = "auto" | "chaos" | "divine";
/** `auto`: those of the league the character plays in; `current`: of the league that runs now; else a league's name. */
export type Whose = string;
export interface OverlayParts {
  session: boolean;
  progress: boolean;
  loot: boolean;
  drops: boolean;
  /** Gold and killed monsters, in both modes. */
  tally: boolean;
  feed: boolean;
}
export type FolderCheck = "ok" | "missingClientDb" | "missingClient";

export interface Settings {
  folder: string | null;
  theme: Theme;
  animations: boolean;
  overlay: boolean;
  overlayScale: number;
  overlayPos: [number, number] | null;
  overlayMode: OverlayMode;
  overlayOpacity: number;
  overlayParts: OverlayParts;
  /** The window that counts monsters by rarity. */
  kills: boolean;
  killsPos: [number, number] | null;
  panelPos: [number, number] | null;
  overlayValuableOnly: boolean;
  valuableFrom: number;
  currency: Currency;
  /** The league whose prices count. */
  prices: Whose;
  autoStart: boolean;
  /** Ask GitHub for a newer version when the program starts. */
  checkUpdates: boolean;
  /** Count what other mods pick up for the player. */
  countTaken: boolean;
  /** What is left out of the loot, its value and the history. */
  hidden: { categories: Category[]; items: { base: string; name: string }[] };
  window: { x: number; y: number; w: number; h: number } | null;
  maximized: boolean;
}
