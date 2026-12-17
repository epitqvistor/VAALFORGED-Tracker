import type { Settings, Theme } from "./api";
import { esc } from "./format";

const COUNTED =
  "Counted: items you pick up from the ground in maps. Not counted: gold, quest items, items you dropped yourself, rewards from windows such as opened Stacked Decks, and items picked up by pets. Uniques and rares are listed without a price.";

const toggle = (name: "animations" | "overlay", label: string, on: boolean) =>
  `<label class="line"><span>${label}</span><input type="checkbox" role="switch" data-set="${name}"${on ? " checked" : ""}></label>`;

const theme = (id: Theme, label: string, now: Theme) =>
  `<button class="look ${id}" data-do="theme" data-theme="${id}" aria-pressed="${id === now}"><i></i>${label}</button>`;

export function settingsPage(s: Settings, problem: string): string {
  const size = Math.round(s.overlayScale * 100);
  return `<h1 class="sc">Settings</h1>
    <div class="line top"><span>Theme</span><span class="looks">${theme("red", "Red", s.theme)}${theme("stars", "Stars", s.theme)}</span></div>
    ${toggle("animations", "Animations", s.animations)}
    ${toggle("overlay", "Overlay in the game", s.overlay)}
    <label class="line"><span>Overlay size</span><span class="size"><input type="range" min="80" max="150" step="5" data-set="size" value="${size}"><output>${size}%</output></span></label>
    <div class="line"><span class="hint">The overlay needs the game in windowed or borderless mode.</span><button class="link" data-do="move-overlay">Move overlay</button></div>
    <div class="line"><span class="path" title="${esc(s.folder ?? "")}">${esc(s.folder ?? "No folder chosen")}</span><button class="link" data-do="folder">Change folder</button></div>
    ${problem ? `<p class="bad">${esc(problem)}</p>` : ""}
    <details><summary>What is counted</summary><p>${COUNTED}</p></details>
    <button class="cta" data-do="close-settings">Done</button>`;
}

/** The settings after a control was used. */
export function changed(s: Settings, control: HTMLInputElement): Settings {
  switch (control.dataset.set) {
    case "animations":
      return { ...s, animations: control.checked };
    case "overlay":
      return { ...s, overlay: control.checked };
    case "size":
      return { ...s, overlayScale: Number(control.value) / 100 };
    default:
      return s;
  }
}
