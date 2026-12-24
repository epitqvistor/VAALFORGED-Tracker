import { version } from "../../../package.json";
import type { Category, Currency, FolderCheck, OverlayMode, OverlayParts, PricesView, Settings, Storage, Theme, Whose } from "../api";
import { count, esc, plural } from "../format";
import { button, CATEGORIES, head, part, select, tabs, toggle } from "../kit";
import { folderProblem } from "../notices";
import type { App, Page } from "../page";
import { updateLine } from "../updates";
import { THEMES } from "../themes";

const PARTS: [keyof OverlayParts, string][] = [
  ["session", "Session numbers"],
  ["progress", "This map against your average"],
  ["loot", "Loot by category"],
  ["drops", "Last valuable drops"],
];

const look = (id: Theme, now: Theme) =>
  `<button class="look ${id}" data-do="theme" data-id="${id}" aria-pressed="${id === now}"><i></i>${THEMES[id].label}</button>`;

const line = (label: string, control: string, hint = "") =>
  `<div class="line"><div><span>${label}</span>${hint ? `<small>${hint}</small>` : ""}</div>${control}</div>`;

const switched = (id: string, label: string, on: boolean, hint = "") =>
  `<label class="line"><div><span>${label}</span>${hint ? `<small>${hint}</small>` : ""}</div><input type="checkbox" role="switch" data-in="${id}"${on ? " checked" : ""}></label>`;

const range = (id: string, label: string, now: number, [min, max, step]: [number, number, number]) =>
  line(label, `<span class="size"><input type="range" min="${min}" max="${max}" step="${step}" data-in="${id}" value="${now}" aria-label="${label}"><output>${now}%</output></span>`);

const KEPT = "Loot keeps the price it was counted with.";

/** What a choice of prices means; a league that is over gives way to the current one. */
function pricesOf(whose: Whose, leagues: readonly string[]): string {
  if (whose === "auto") return `Standard's for characters in Standard, the current league's for all others. ${KEPT}`;
  if (whose === "current") return `Those of the league that runs now, for every character. A new league takes over by itself. ${KEPT}`;
  if (leagues.length && !leagues.includes(whose)) return `${whose} is over, so the current league's prices count.`;
  return `For every character. What is seldom traded there is estimated from the current league. ${KEPT}`;
}

/** The leagues in the list, the chosen one even when there are no prices of it. */
function choices(whose: Whose, leagues: readonly string[]): [string, string][] {
  const named = whose === "auto" || whose === "current" || leagues.includes(whose) ? leagues : [...leagues, whose];
  return [["auto", "Automatic"], ["current", leagues[0] ? `Current league (${leagues[0]})` : "Current league"], ...named.map((l): [string, string] => [l, l])];
}

const bytes = (n: number) => (n < 1e6 ? `${Math.max(1, Math.round(n / 1024))} KB` : `${(n / 1048576).toFixed(1)} MB`);

/** The settings after a control was used; `null` when it sets nothing. */
export function changed(s: Settings, id: string, value: string, checked: boolean): Partial<Settings> | null {
  if (id.startsWith("part-")) return { overlayParts: { ...s.overlayParts, [id.slice(5)]: checked } };
  if (id.startsWith("count-")) {
    const kind = id.slice(6) as Category;
    const others = s.hidden.categories.filter((c) => c !== kind);
    return { hidden: { ...s.hidden, categories: checked ? others : [...others, kind] } };
  }
  switch (id) {
    case "animations":
    case "overlay":
    case "autoStart":
    case "overlayValuableOnly":
    case "kills":
    case "checkUpdates":
    case "countTaken":
      return { [id]: checked };
    case "feed":
    case "tally":
      return { overlayParts: { ...s.overlayParts, [id]: checked } };
    case "size":
      return { overlayScale: Number(value) / 100 };
    case "opacity":
      return { overlayOpacity: Number(value) / 100 };
    case "valuableFrom": {
      const from = Number(value);
      return value.trim() && from >= 1 && from <= 1e6 ? { valuableFrom: from } : null;
    }
    case "prices":
      return { prices: value };
    default:
      return null;
  }
}

export function settingsPage(app: App, check: () => FolderCheck): Page {
  let storage: Storage | null = null;
  let leagues: string[] = [];
  let exported = "";
  return {
    async load() {
      const [kept, prices] = await Promise.all([app.call<Storage>("get_storage").catch(() => null), app.call<PricesView | null>("get_prices").catch(() => null)]);
      storage = kept;
      leagues = prices?.leagues ?? [];
    },
    html() {
      const s = app.settings;
      const usable = app.state.setup.kind === "ready";
      const problem = folderProblem[check()];
      const expanded = s.overlayMode === "expanded";
      const u = app.updates.now;
      const busy = u.kind === "checking" || u.kind === "loading";
      return `${head("Settings", "Changes are saved as you make them.")}<div class="scroll page" data-k="settings"><div class="sets">
        ${part("General", `${line("LocalExile folder", button("folder", "Change folder"), `<span class="path" title="${esc(s.folder ?? "")}">${esc(s.folder ?? "None chosen")}</span>`)}
          ${problem ? `<p class="bad">${esc(problem)}</p>` : ""}${line(`Version ${version}`, "version" in u && u.version && !busy ? button("update-show", "Update") : button("update-check", "Check for updates", "", busy ? " disabled" : ""), updateLine(u))}
          ${switched("checkUpdates", "Look for updates at start", s.checkUpdates, "Asks GitHub for the newest version. Nothing is installed before you say so.")}`)}
        ${part("Appearance", `<div class="looks">${(Object.keys(THEMES) as Theme[]).map((id) => look(id, s.theme)).join("")}</div>
          ${switched("animations", "Animations", s.animations, "Embers, glows and the painting that leans away from the cursor")}`)}
        ${part("Overlay", `${switched("overlay", "Show the overlay in the game", s.overlay, "Needs the game in windowed or borderless mode. Clicks go through it.")}
          ${line("Mode", tabs("overlay-mode", s.overlayMode, [["compact", "Compact"], ["expanded", "Expanded"]], "Overlay mode"), expanded ? "The map and its loot, and a panel for the session that you place on its own" : "The map's time and value, with the session in small")}
          ${range("size", "Size", Math.round(s.overlayScale * 100), [80, 150, 5])}
          ${range("opacity", "Opacity", Math.round(s.overlayOpacity * 100), [40, 100, 5])}
          <div class="group"${expanded ? "" : " hidden"}><p class="soft">In the expanded panel</p>${PARTS.map(([id, label]) => toggle(`part-${id}`, label, s.overlayParts[id])).join("")}</div>
          ${switched("tally", "Gold and kills", s.overlayParts.tally, "A line under the overlay, in both modes")}
          ${switched("kills", "Kill counter", s.kills, "A small window of its own: normal, magic, rare and boss monsters")}
          ${switched("feed", "Tell each pickup", s.overlayParts.feed, "Items slide in under the overlay for 8 seconds")}
          ${switched("overlayValuableOnly", "Only valuable pickups", s.overlayValuableOnly)}
          ${line("Place", `<span class="row">${button("move-overlay", "Move it")}${button("reset-overlay", "Back to the start", "quiet")}</span>`, "Of the overlay, the expanded panel and the kill counter, each on its own")}`)}
        ${part("Tracking", `${switched("autoStart", "Start a session by itself", s.autoStart, "When you enter a map and none is running")}
          ${switched("countTaken", "Count what other mods pick up", s.countTaken, "Turn on if a mod picks loot up for you: auto-loot, auto-stash, a loot pet. Off, only what you click counts.")}
          <p class="soft wrap"><b>Counted:</b> items you pick up from the ground in maps, the gold that comes in, and the monsters you and your minions kill. Every unique monster counts as a boss.</p>
          <p class="soft wrap"><b>Not counted:</b> quest items, items you dropped yourself, rewards from windows such as opened Stacked Decks, and, in a party, what another mod picks up for you.</p>`)}
        ${part("What counts", `${CATEGORIES.map((c) => switched(`count-${c.id}`, c.label, !s.hidden.categories.includes(c.id))).join("")}
          <p class="soft wrap">What you turn off leaves the loot, its value and the profit everywhere, your history too. Turn it on and it comes back. To leave out one item, open it on the Loot page.</p>
          ${s.hidden.items.length ? `<ul class="hidden-items">${s.hidden.items.map((i, n) => `<li class="line"><span>${esc(i.name)}</span>${button("unhide", "Count again", "quiet", ` data-id="${n}"`)}</li>`).join("")}</ul>` : ""}`)}
        ${part("Pricing", `${line("Write values in", tabs("currency", s.currency, [["auto", "Both"], ["chaos", "Chaos"], ["divine", "Divine"]], "Currency"), s.currency === "auto" ? "Divine Orbs from one of them up, Chaos Orbs below" : "")}
          ${line("Prices of", select("prices", s.prices, choices(s.prices, leagues), "Prices of"), esc(pricesOf(s.prices, leagues)))}
          <label class="line"><div><span>Valuable from</span><small>Lit in tables, shown among the valuable drops</small></div><span class="size"><input type="number" min="1" max="1000000" step="5" data-in="valuableFrom" value="${s.valuableFrom}"><output>chaos</output></span></label>
          <p class="soft wrap">Prices come from the official Currency Exchange, once an hour, straight from GGG: no price mod is needed. What Faustus asks in your game can differ. What the exchange does not trade, such as uniques, maps and gems, is priced by poe.ninja. Rares have no price.</p>`)}
        ${part("Data storage", `${usable && storage ? `${line("Saved", `<span class="soft">${bytes(storage.size)}</span>`, `${plural(storage.sessions, "session")}, ${plural(storage.maps, "map")}, ${count(storage.pickups)} pickups`)}
          ${line("Where", "", `<span class="path" title="${esc(storage.dir)}">${esc(storage.dir)}</span>`)}
          ${line("All loot as a table", button("export", "Export CSV"), exported ? `Saved as ${esc(exported)}` : "Opens in Excel and other spreadsheets")}` : `<p class="nothing">Nothing is saved yet.</p>`}`)}
        </div></div>`;
    },
    async act(what, b) {
      const id = b.dataset.id;
      switch (what) {
        case "overlay-mode":
          app.change({ overlayMode: id as OverlayMode });
          return true;
        case "currency":
          app.change({ currency: id as Currency });
          return true;
        case "unhide": {
          const h = app.settings.hidden;
          app.change({ hidden: { ...h, items: h.items.filter((_, n) => n !== Number(id)) } });
          return true;
        }
        case "reset-overlay":
          await app.call("reset_overlay");
          return true;
        case "export":
          exported = (await app.call<string | null>("export_loot")) ?? exported;
          app.redraw();
          return true;
        default:
          return false;
      }
    },
    input(c) {
      const next = changed(app.settings, c.dataset.in!, c.value, (c as HTMLInputElement).checked);
      if (next) app.change(next);
    },
  };
}
