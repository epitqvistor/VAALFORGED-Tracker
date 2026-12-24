import type { AppState, FolderCheck, Notice } from "./api";
import { esc } from "./format";
import { button, empty } from "./kit";

export const folderProblem: Record<FolderCheck, string> = {
  ok: "",
  missingClientDb: "This folder has no data\\client.db. Start LocalExile once, then choose it again.",
  missingClient: "This folder has no Client\\Bundles2.",
};

/** The window before LocalExile is found. */
export function setUp(state: AppState, check: FolderCheck = "ok"): string {
  const choose = button("folder", "Choose folder", "forged");
  if (state.setup.kind === "failed") return empty("LocalExile could not be read", esc(state.setup.text), choose);
  return empty("Where is LocalExile?", esc(folderProblem[check] || "Choose the folder that holds Client and data."), choose);
}

/** Said where values would be, before there is any price. */
export const noPrices = (why: string | null) =>
  why === null ? "Prices are on their way from GGG. The first ones take about a minute." : `No prices: GGG publishes them, but ${why}.`;

export function notice(n: Notice, why: string | null = null): string {
  if (n.kind === "modNotRunning") {
    return `<p><b>The tracker mod is not running</b> Install Vaalforged Tracker in Waypoint, then restart LocalExile.</p>`;
  }
  return `<p>${esc(n.kind === "noPrices" ? noPrices(why) : n.text)}</p>`;
}

export const question = (hoursAgo: number) =>
  `<p>Your last map was ${hoursAgo} hours ago.</p>${button("continue", "Continue that session")}${button("separate", "Keep the new one", "quiet")}`;
