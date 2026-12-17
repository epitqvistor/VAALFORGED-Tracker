import type { AppState, FolderCheck, Notice } from "./api";
import { esc, money, plural } from "./format";

export const folderProblem: Record<FolderCheck, string> = {
  ok: "",
  missingClientDb: "This folder has no data\\client.db. Start LocalExile once, then choose it again.",
  missingClient: "This folder has no Client\\Bundles2.",
};

/** The window without a session: the first start, or between sessions. */
export function idle(state: AppState, check: FolderCheck = "ok"): string {
  const page = (head: string, text: string, action: string, label: string) =>
    `<section class="idle"><h1 class="sc">${head}</h1><p>${esc(text)}</p><button class="cta" data-do="${action}">${label}</button></section>`;
  if (state.setup.kind === "needsFolder") {
    return page("Where is LocalExile?", folderProblem[check] || "Choose the folder that holds Client and data.", "folder", "Choose folder");
  }
  if (state.setup.kind === "failed") return page("LocalExile could not be read", state.setup.text, "folder", "Choose folder");
  const last = state.lastSaved;
  return page(
    "No session running",
    last
      ? `Your last one is saved in History: ${plural(last.maps, "map")}, ${money(last.chaos, last.divine)}.`
      : "Open a map to start your first session, or start one now.",
    "start",
    "Start session",
  );
}

export function notice(n: Notice): string {
  if (n.kind === "modNotRunning") {
    return `<p><b>The tracker mod is not running</b> Install Vaalforged Tracker in Waypoint, then restart LocalExile.</p>`;
  }
  return `<p>${n.kind === "noPrices" ? "No prices: turn on the Live Economy mod to see values." : esc(n.text)}</p>`;
}

export const question = (hoursAgo: number) =>
  `<p>Your last map was ${hoursAgo} hours ago.</p> <button data-do="continue">Continue that session</button> <button data-do="separate">Keep the new one</button>`;
