import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { OverlayView, Theme } from "./api";
import "./base.css";
import { $, morph, watchMissingPictures } from "./dom";
import { overlayHtml } from "./overlay-view";
import "./overlay.css";

interface Page {
  view: OverlayView | null;
  moving: boolean;
  theme: Theme;
  animations: boolean;
}

const root = $("#ov");
let page: Page | null = null;
let received = 0;
let newest = 0;

function draw(): void {
  if (!page) return;
  morph(root, overlayHtml(page.view, Date.now(), (performance.now() - received) / 1000, page.moving));
}

watchMissingPictures();
await listen<Page>("overlay", ({ payload }) => {
  page = payload;
  received = performance.now();
  document.documentElement.classList.toggle("stars", page.theme === "stars");
  document.documentElement.classList.toggle("still", !page.animations);
  document.documentElement.classList.toggle("moving", page.moving);
  const last = page.view?.recent[0]?.t ?? 0;
  draw();
  if (last > newest && Date.now() - last < 2000) {
    const ring = root.querySelector<HTMLElement>(".ov");
    ring?.classList.remove("hit");
    void ring?.offsetWidth; // starts the flash again
    ring?.classList.add("hit");
  }
  newest = last;
});
setInterval(draw, 400);

document.addEventListener("pointerdown", (e) => {
  if (page?.moving && e.button === 0 && !(e.target as Element).closest("button")) void getCurrentWindow().startDragging();
});
document.addEventListener("click", (e) => {
  if ((e.target as Element).closest('[data-do="done"]')) void invoke("finish_moving");
});
await invoke("overlay_ready");
