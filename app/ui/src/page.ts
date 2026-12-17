import type { AppState, Settings } from "./api";
import type { Updates } from "./updates";

export type PageId = "overview" | "session" | "maps" | "loot" | "stash" | "economy" | "history" | "settings";

/** What a page may use of the window around it. */
export interface App {
  state: AppState;
  settings: Settings;
  updates: Updates;
  call<T>(name: string, args?: Record<string, unknown>): Promise<T>;
  /** Draws the open page again. */
  redraw(): void;
  go(page: PageId): Promise<void>;
  /** Opens a saved session. */
  open(id: number): Promise<void>;
  change(settings: Partial<Settings>): void;
}

export interface Page {
  html(): string;
  /** Asks for what the page shows; called when it opens and when something new was saved. */
  load?(): Promise<void>;
  /** A button of the page; `false` when it is none of its own. */
  act?(what: string, button: HTMLElement): unknown;
  input?(control: HTMLInputElement | HTMLSelectElement): unknown;
  /** Steps back out of something; `false` when there was nothing to leave. */
  escape?(): boolean;
}
