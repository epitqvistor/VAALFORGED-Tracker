import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { AppState, FolderCheck, HistoryRow, MapView, SessionView, Settings, Theme } from "./api";
import "./base.css";
import { $, morph, preload, watchMissingPictures } from "./dom";
import { setUpFrame, windowActions, windowButtons } from "./frame";
import { renderHistory, SavedSession } from "./history";
import "./main.css";
import { followCursor, startMotion } from "./motion";
import { folderProblem, idle, notice, question } from "./notices";
import { renderSession } from "./session";
import { changed, settingsPage } from "./settings";

let state: AppState;
let settings: Settings;
let received = 0;
let page: "live" | "history" = "live";
let rows: HistoryRow[] = [];
/** The saved session being looked at, on the history page. */
let saved: SavedSession | null = null;
/** The map the player chose to look at; `null` follows the newest one. */
let chosen: number | null = null;
/** The chain stays where the player scrolled it. */
let scrolled = false;
let lastMap: number | undefined;
/** What was wrong with the folder just picked. */
let check: FolderCheck = "ok";

const motion = startMotion($(".scene"));
/** Rust tells when the window is hidden or the game is in front. */
let seen = true;
const calm = matchMedia("(prefers-reduced-motion: reduce)");
const move = () => motion.setRunning(seen && settings.animations && !calm.matches);

const win = $("#win");
const dialog = $<HTMLDialogElement>("#settings");

/** The session with the seconds that went by since it was sent. */
function ticking(s: SessionView): SessionView {
  const late = (performance.now() - received) / 1000;
  let extra = 0;
  const maps = s.maps.map((m): MapView => {
    if (!m.live) return m;
    extra = late;
    return { ...m, seconds: m.seconds + late };
  });
  return { ...s, seconds: s.seconds + extra, maps };
}

const followNewest = () => {
  if (page === "live" && chosen === null && !scrolled && state.session) $(".chain").scrollLeft = 1e6;
};

function draw(): void {
  if (!state) return;
  const usable = state.setup.kind === "ready";
  const tab = (id: string, label: string) =>
    `<button data-do="${id}"${page === id ? ' aria-current="page"' : ""}>${label}</button>`;
  morph($("#top"), `<nav class="nav">${usable ? tab("live", "Current session") + tab("history", "History") : ""}</nav><div class="ctl">${windowButtons}</div>`);
  $("#shell").classList.toggle("full", !usable || (page === "live" && !state.session));
  document.documentElement.classList.toggle("bare", !usable);

  const asks = usable && page === "live" ? state.session?.asksAbout : null;
  morph($("#note"), asks ? question(asks.hoursAgo) : usable && state.notice ? notice(state.notice) : "");

  if (!usable) morph(win, idle(state, check));
  else if (saved) saved.draw();
  else if (page === "history") renderHistory(win, rows);
  else if (!state.session) morph(win, idle(state));
  else {
    const s = ticking(state.session);
    const newest = s.maps.at(-1)?.id;
    renderSession(win, s, chosen ?? newest ?? 0, { actions: `<button class="cta" data-do="end">End session</button>` });
    if (newest !== lastMap) {
      lastMap = newest;
      followNewest();
    }
  }
}

/** Another page starts from scratch, so nothing of the old one shows through. */
function turnTo(next: typeof page): void {
  page = next;
  saved = null;
  lastMap = undefined;
  win.replaceChildren();
  draw();
}

async function showHistory(): Promise<void> {
  rows = await invoke<HistoryRow[]>("get_history");
  turnTo("history");
}

async function open(id: number): Promise<void> {
  const view = await invoke<SessionView>("get_session", { id });
  saved = new SavedSession(view, win, invoke, () => void showHistory());
  win.replaceChildren();
  draw();
  const chain = $(".chain");
  const node = chain.querySelector<HTMLElement>("[aria-pressed=true]");
  if (node) chain.scrollLeft = node.offsetLeft - chain.clientWidth / 2 + node.offsetWidth / 2;
}

const drawSettings = () => morph(dialog, settingsPage(settings, folderProblem[check]));

async function setTheme(theme: Theme): Promise<void> {
  await preload(theme);
  document.documentElement.classList.toggle("stars", theme === "stars");
}

let saving: ReturnType<typeof setTimeout> | undefined;
function change(next: Settings): void {
  settings = next;
  move();
  drawSettings();
  clearTimeout(saving);
  saving = setTimeout(() => void invoke("save_settings", { settings }), 80);
}

async function pickFolder(): Promise<void> {
  const answer = await invoke<FolderCheck | null>("pick_folder");
  if (answer === null) return;
  check = answer;
  // Every picture comes from that folder, so the page starts again with the new ones.
  if (check === "ok") location.reload();
  else {
    drawSettings();
    draw();
  }
}

const actions: Record<string, (button: HTMLElement) => unknown> = {
  ...windowActions,
  live: () => turnTo("live"),
  history: showHistory,
  open: (b) => open(Number(b.dataset.k)),
  map: (b) => {
    const id = Number(b.dataset.k);
    chosen = id === state.session?.maps.at(-1)?.id ? null : id;
    if (chosen === null) scrolled = false;
    draw();
  },
  start: () => invoke("start_session"),
  end: () => invoke("end_session"),
  continue: () => invoke("answer_question", { keepGoing: true }),
  separate: () => invoke("answer_question", { keepGoing: false }),
  folder: pickFolder,
  settings: async () => {
    settings = await invoke<Settings>("get_settings");
    check = "ok";
    drawSettings();
    dialog.showModal();
  },
  "move-overlay": () => invoke("move_overlay"),
  "close-settings": () => dialog.close(),
  theme: async (b) => {
    const theme = b.dataset.theme as Theme;
    change({ ...settings, theme });
    await setTheme(theme);
  },
};

const accept = (next: AppState) => {
  if (next.session?.id !== state?.session?.id) {
    chosen = null;
    scrolled = false;
    lastMap = undefined;
  }
  state = next;
  received = performance.now();
  draw();
};

/** Something the player asked for did not work: say so where the notices are. */
const complain = (e: unknown) => {
  if (state) accept({ ...state, notice: { kind: "problem", text: String(e) } });
};

watchMissingPictures();
document.addEventListener("click", async (e) => {
  const on = e.target as Element;
  if (on === dialog) return dialog.close(); // the dimmed page around it
  const button = on.closest<HTMLElement>("[data-do]");
  if (!button) return;
  const what = button.dataset.do!;
  try {
    if (saved && win.contains(button) && (await saved.act(what, button))) return;
    await actions[what]?.(button);
  } catch (problem) {
    complain(problem);
  }
});
document.addEventListener("keydown", (e) => {
  if (e.key === "Enter" && (e.target as Element).matches(".rename")) $('[data-do="save-name"]').click();
  if (e.key === "Escape" && !dialog.open && !saved?.escape() && saved) void showHistory().catch(complain);
});
dialog.addEventListener("input", (e) => change(changed(settings, e.target as HTMLInputElement)));
document.addEventListener(
  "wheel",
  (e) => {
    const chain = (e.target as Element).closest(".chain");
    if (!chain || e.ctrlKey) return;
    chain.scrollLeft += e.deltaY || e.deltaX;
    scrolled = chain.scrollLeft + chain.clientWidth < chain.scrollWidth - 4;
  },
  { passive: true },
);

settings = await invoke<Settings>("get_settings");
await setTheme(settings.theme);
await listen<AppState>("state", (e) => accept(e.payload));
await listen<number | null>("looted", (e) => motion.loot(e.payload));
await listen<boolean>("motion", (e) => {
  seen = e.payload;
  move();
});
calm.addEventListener("change", move);
followCursor($("#shell"), $(".scene"));
move();
accept(await invoke<AppState>("get_state"));
setUpFrame(() => {
  draw();
  followNewest();
});
setInterval(() => seen && page === "live" && state.session?.maps.some((m) => m.live) && draw(), 1000);
await document.fonts.ready;
await invoke("ready");
