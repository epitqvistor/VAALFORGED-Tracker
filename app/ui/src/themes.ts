// The looks of the program. Their colours are in base.css, their pictures come from the game.
import type { Theme } from "./api";

export interface Look {
  label: string;
  /** Slow lights all over the painting, not embers that rise from its heart. */
  calm: boolean;
  /** The colour around a light and the one in its middle. */
  glow: string;
  core: string;
}

export const THEMES: Record<Theme, Look> = {
  red: { label: "Red", calm: false, glow: "#ff5a1e", core: "#ffd08a" },
  stars: { label: "Stars", calm: true, glow: "#8fc4ff", core: "#eaf4ff" },
  abyss: { label: "Abyss", calm: false, glow: "#6fe02a", core: "#e6ffb0" },
  breach: { label: "Breach", calm: false, glow: "#a63cff", core: "#efcfff" },
  maven: { label: "Maven", calm: true, glow: "#5a96ff", core: "#ffe9b8" },
  delirium: { label: "Delirium", calm: true, glow: "#aeb8d0", core: "#f4f6ff" },
};

/** A variable of the stylesheet and the piece of the window it holds. */
const PIECES = {
  "corner-tl": "corner-tl", "corner-tr": "corner-tr", "side-l": "side-l", "side-r": "side-r",
  rail: "top", jewel: "jewel", "crest-t": "crest-top", "crest-b": "crest-bottom", plate: "plate",
};

const pictures = (theme: Theme): [string, string][] => [
  ["painting", `http://art.localhost/painting/${theme}`],
  ...Object.entries(PIECES).map(([name, piece]): [string, string] => [name, `http://art.localhost/ui/${theme}/${piece}`]),
];

let worn: Theme | null = null;

export const look = (): Look => THEMES[worn ?? "red"];

/** Puts a look on the page. */
export function wear(theme: Theme): void {
  if (theme === worn) return;
  const { classList, style } = document.documentElement;
  if (worn) classList.remove(worn);
  classList.add(theme);
  for (const [name, url] of pictures(theme)) style.setProperty(`--${name}`, `url(${url})`);
  worn = theme;
}

/** Waits until a look's pictures are there, so the window never shows half a frame; gives up after a few seconds. */
export async function preload(theme: Theme): Promise<void> {
  const loads = pictures(theme).map(([, url]) => {
    const img = new Image();
    img.src = url;
    return img.decode().catch(() => {});
  });
  await Promise.race([Promise.all(loads), new Promise((done) => setTimeout(done, 8000))]);
}
