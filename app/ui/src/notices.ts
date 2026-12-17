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

export function notice(n: Notice): string {
  if (n.kind === "modNotRunning") {
    return `<p><b>The tracker mod is not running</b> Install Vaalforged Tracker in Waypoint, then restart LocalExile.</p>`;
  }
  return `<p>${n.kind === "noPrices" ? "No prices: turn on the Live Economy mod or LE.trade to see values." : esc(n.text)}</p>`;
}

export const question = (hoursAgo: number) =>
  `<p>Your last map was ${hoursAgo} hours ago.</p>${button("continue", "Continue that session")}${button("separate", "Keep the new one", "quiet")}`;
