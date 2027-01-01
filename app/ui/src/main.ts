import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { AppState, FolderCheck, MapView, SessionView, Settings, Theme } from "./api";
import "./base.css";
import { $, morph, watchMissingPictures } from "./dom";
import { clock, setCurrency } from "./format";
import { setUpFrame, windowActions, windowButtons } from "./frame";
import "./main.css";
import { followCursor, startMotion } from "./motion";
import { notice, question, setUp } from "./notices";
import type { App, Page, PageId } from "./page";
import { economyPage } from "./pages/economy";
import { historyPage } from "./pages/history";
import { lootPage } from "./pages/loot";
import { mapsPage } from "./pages/maps";
import { overviewPage } from "./pages/overview";
import { sessionPage } from "./pages/session";
import { settingsPage } from "./pages/settings";
import { stashPage } from "./pages/stash";
import { preload, wear } from "./themes";
import { startTips } from "./tips";
import { Updates, updateMessage } from "./updates";

let state: AppState;
let settings: Settings;
let received = 0;
/** What was wrong with the folder just picked. */
let check: FolderCheck = "ok";

const shell = $("#shell");
const win = $("#win");
const motion = startMotion($(".scene"));
/** Rust tells when the window is hidden or the game is in front. */
let seen = true;
const calm = matchMedia("(prefers-reduced-motion: reduce)");
const move = () => motion.setRunning(seen && settings.animations && !calm.matches);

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

const updates = new Updates((name) => invoke(name), () => draw());

const app: App = {
  updates,
  get state() {
    return state.session ? { ...state, session: ticking(state.session) } : state;
  },
  get settings() {
    return settings;
  },
  call: (name, args) => invoke(name, args),
  redraw: () => draw(),
  go: (page) => turnTo(page),
  async open(id) {
    await history.show(id);
    await turnTo("history");
  },
  change(next) {
    settings = { ...settings, ...next };
    setCurrency(settings.currency);
    move();
    draw();
    clearTimeout(saving);
    saving = setTimeout(() => void invoke("save_settings", { settings }).catch(complain), 80);
  },
};
let saving: ReturnType<typeof setTimeout> | undefined;

const history = historyPage(app);
const pages: Record<PageId, Page> = {
  overview: overviewPage(app),
  session: sessionPage(app),
  maps: mapsPage(app),
  loot: lootPage(app),
  stash: stashPage(app),
  economy: economyPage(app),
  history,
  settings: settingsPage(app, () => check),
};
let page: PageId = "overview";

const LEFT: [PageId, string][] = [["overview", "Overview"], ["session", "Session"], ["maps", "Maps"], ["loot", "Loot"]];
const RIGHT: [PageId, string][] = [["stash", "Stash"], ["economy", "Economy"], ["history", "History"]];

function draw(): void {
  if (!state) return;
  const usable = state.setup.kind === "ready";
  const on = usable || page === "settings" ? page : null;
  const tab = ([id, label]: [PageId, string]) => `<button data-do="go" data-id="${id}"${on === id ? ' aria-current="page"' : ""}>${label}</button>`;
  morph($("#top"), `<nav aria-label="Pages">${usable ? `<div>${LEFT.map(tab).join("")}</div><div>${RIGHT.map(tab).join("")}</div>` : ""}</nav><div class="ctl">${windowButtons(on === "settings")}</div>`);
  morph(win, on ? pages[on].html() : setUp(state, check));
  shell.dataset.page = on ?? "setup";
  shell.classList.toggle("full", !!win.querySelector(":scope > .empty") && !win.querySelector(":scope > .strip"));
  document.documentElement.classList.toggle("bare", !usable);

  const asks = usable ? state.session?.asksAbout : null;
  morph($("#note"), asks ? question(asks.hoursAgo) : usable && state.notice ? notice(state.notice, state.noNewPrices) : "");
  const message = $<HTMLDialogElement>("#update");
  // It empties only when it opens again, so that nothing jumps while it goes.
  if (updates.asking) morph(message, updateMessage(updates.now));
  if (updates.asking && !message.open) message.showModal();
  else if (!updates.asking && message.open) message.close();
  settleTip();
}

const settleTip = startTips(shell);

/** Pages read what they show from the saved history; a burst of pickups must not read it every time. */
const FRESH = 4000;
let loading = false;
let loadedAt = 0;
let stale: ReturnType<typeof setTimeout> | undefined;
async function load(): Promise<void> {
  const now = page;
  clearTimeout(stale);
  stale = undefined;
  if (!pages[now].load || state.setup.kind !== "ready") return;
  loading = true;
  try {
    await pages[now].load!();
  } finally {
    loading = false;
    loadedAt = performance.now();
  }
  if (page === now) draw();
}
/** Something new was saved: the open page shows it soon. */
function refresh(): void {
  if (stale !== undefined || loading || !pages[page].load || !seen) return;
  stale = setTimeout(() => void load().catch(complain), Math.max(0, FRESH - (performance.now() - loadedAt)));
}

/** Another page starts from scratch, so nothing of the old one shows through. */
async function turnTo(next: PageId): Promise<void> {
  const other = next !== page;
  page = next;
  if (other) win.replaceChildren();
  await load();
  draw();
}

async function setTheme(theme: Theme): Promise<void> {
  await preload(theme);
  wear(theme);
}

async function pickFolder(): Promise<void> {
  const answer = await invoke<FolderCheck | null>("pick_folder");
  if (answer === null) return;
  check = answer;
  // Every picture comes from that folder, so the page starts again with the new ones.
  if (check === "ok") location.reload();
  else draw();
}

const actions: Record<string, (button: HTMLElement) => unknown> = {
  ...windowActions,
  go: (b) => {
    // The tab of the open page leads back to its first view.
    if (b.dataset.id === page) while (pages[page].escape?.());
    return turnTo(b.dataset.id as PageId);
  },
  session: () => turnTo("session"),
  open: (b) => app.open(Number(b.dataset.k)),
  start: () => invoke("start_session"),
  end: () => invoke("end_session"),
  pause: () => invoke("pause_session"),
  resume: () => invoke("resume_session"),
  continue: () => invoke("answer_question", { keepGoing: true }),
  separate: () => invoke("answer_question", { keepGoing: false }),
  folder: pickFolder,
  "update-check": () => updates.check(),
  "update-show": () => updates.ask(true),
  "update-later": () => updates.ask(false),
  update: () => updates.install(),
  "move-overlay": () => invoke("move_overlay"),
  theme: async (b) => {
    const theme = b.dataset.id as Theme;
    app.change({ theme });
    await setTheme(theme);
  },
};

const accept = (next: AppState) => {
  // Another session, or one saved or renamed: what a page has loaded no longer holds.
  const other = !!state && (next.session?.id !== state.session?.id || next.lastSaved?.id !== state.lastSaved?.id || next.lastSaved?.name !== state.lastSaved?.name || (next.notice?.kind === "noPrices") !== (state.notice?.kind === "noPrices") || (page === "stash" && next.stash !== state.stash));
  state = next;
  received = performance.now();
  draw();
  if (other) void load().catch(complain);
  else refresh();
};

/** Something the player asked for did not work: say so where the notices are. */
const complain = (e: unknown) => {
  if (!state) return;
  state = { ...state, notice: { kind: "problem", text: String(e) } };
  draw();
};

async function run(button: HTMLElement): Promise<void> {
  const what = button.dataset.do!;
  try {
    if (win.contains(button) && page in pages && (state.setup.kind === "ready" || page === "settings")) {
      const own = await pages[page].act?.(what, button);
      if (own !== false && own !== undefined) return;
    }
    await actions[what]?.(button);
  } catch (problem) {
    complain(problem);
  }
}

watchMissingPictures();
document.addEventListener("click", (e) => {
  const button = (e.target as Element).closest<HTMLElement>("[data-do]");
  if (button) void run(button);
});
document.addEventListener("keydown", (e) => {
  const on = e.target as HTMLElement;
  if (e.key === "Enter" && on.matches(".rename")) $('[data-do="save-name"]').click();
  else if ((e.key === "Enter" || e.key === " ") && on.matches("tr[data-do]")) {
    e.preventDefault();
    void run(on);
  } else if (e.key === "Escape") {
    // First whatever is being searched for, then the page steps back.
    if (on instanceof HTMLInputElement && on.type === "search" && on.value) return;
    pages[page].escape?.();
  }
});
$("#update").addEventListener("cancel", (e) => {
  e.preventDefault();
  updates.ask(false);
});
document.addEventListener("input", (e) => {
  const control = e.target as HTMLInputElement | HTMLSelectElement;
  if (win.contains(control) && control.dataset.in) void Promise.resolve(pages[page].input?.(control)).catch(complain);
});

settings = await invoke<Settings>("get_settings");
setCurrency(settings.currency);
await setTheme(settings.theme);
await listen<AppState>("state", (e) => accept(e.payload));
await listen<Settings>("settings", (e) => {
  settings = e.payload;
  draw();
});
await listen<number | null>("looted", (e) => motion.loot(e.payload));
await listen<boolean>("motion", (e) => {
  seen = e.payload;
  move();
  if (seen) refresh();
});
await listen<number | null>("update-progress", (e) => updates.progress(e.payload));
calm.addEventListener("change", move);
followCursor(shell, $(".scene"));
move();
accept(await invoke<AppState>("get_state"));
await load().catch(complain);
setUpFrame(draw);

// Only the clocks move every second; the numbers that follow from them every ten.
let beat = 0;
setInterval(() => {
  if (!seen || !state.session?.maps.some((m) => m.live)) return;
  if (++beat % 10 === 0 && (page === "overview" || page === "session") && !win.contains(document.activeElement?.closest("input") ?? null)) return draw();
  for (const el of win.querySelectorAll<HTMLElement>("[data-live]")) el.textContent = clock((Date.now() - Number(el.dataset.live)) / 1000);
}, 1000);
await document.fonts.ready;
await invoke("ready");
// Again every hour: a version that comes out meanwhile, or that GitHub did not tell of yet, must not wait for the next start.
const look = () => void (settings.checkUpdates && updates.look());
look();
setInterval(look, 3_600_000);
