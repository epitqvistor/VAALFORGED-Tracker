import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { Currency, OverlayView, Theme } from "./api";
import "./base.css";
import { $, morph, watchMissingPictures } from "./dom";
import { setCurrency } from "./format";
import { type Look, overlayHtml } from "./overlay-view";
import "./overlay.css";

interface Page extends Look {
  view: OverlayView | null;
  theme: Theme;
  animations: boolean;
  opacity: number;
  valuableFrom: number;
  currency: Currency;
}

const root = $("#ov");
let page: Page | null = null;
let received = 0;
let newest = 0;
let height = 0;

/** Room for three pickups, kept free so that the window does not change its size with each of them. */
const FEED = 122;
/** The band, with what is asked while it is moved. */
const LEAST = 204;

function draw(): void {
  if (!page) return;
  morph(root, overlayHtml(page.view, Date.now(), (performance.now() - received) / 1000, page));
  const panel = root.querySelector<HTMLElement>(".panel");
  const taken = panel ? panel.offsetTop + panel.offsetHeight : 82;
  const next = Math.max(LEAST, taken + FEED);
  root.style.setProperty("--below", `${taken + 8}px`);
  if (next !== height) {
    height = next;
    void invoke("overlay_height", { height });
  }
}

watchMissingPictures();
await listen<Page>("overlay", ({ payload }) => {
  page = payload;
  received = performance.now();
  setCurrency(page.currency);
  const html = document.documentElement;
  html.classList.toggle("stars", page.theme === "stars");
  html.classList.toggle("still", !page.animations);
  html.classList.toggle("moving", page.moving);
  root.style.opacity = String(page.moving ? 1 : page.opacity);
  const last = page.view?.recent[0]?.t ?? 0;
  draw();
  if (last > newest && Date.now() - last < 2000) {
    const ring = root.querySelector<HTMLElement>(".ov");
    const dear = (page.view?.recent[0]?.chaos ?? 0) >= page.valuableFrom;
    ring?.classList.remove("hit", "dear");
    void ring?.offsetWidth; // starts the flash again
    ring?.classList.add("hit");
    ring?.classList.toggle("dear", dear);
  }
  newest = last;
});
setInterval(draw, 400);

document.addEventListener("pointerdown", (e) => {
  if (page?.moving && e.button === 0 && !(e.target as Element).closest("button")) void getCurrentWindow().startDragging();
});
document.addEventListener("click", (e) => {
  const what = (e.target as Element).closest<HTMLElement>("[data-do]")?.dataset.do;
  if (!what || !page) return;
  if (what === "done") return void invoke("finish_moving");
  const step = { smaller: -0.1, larger: 0.1 }[what] ?? 0;
  // Kept at once: the next click may come before the program's answer.
  page.scale = Math.min(1.5, Math.max(0.8, Math.round((page.scale + step) * 20) / 20));
  const mode = what !== "mode" ? page.mode : page.mode === "compact" ? "expanded" : "compact";
  void invoke("change_overlay", { mode, scale: page.scale });
});
await invoke("overlay_ready");
