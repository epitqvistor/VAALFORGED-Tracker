import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { Currency, OverlayView, Theme } from "./api";
import "./base.css";
import { $, morph, watchMissingPictures } from "./dom";
import { setCurrency } from "./format";
import { type Look, panelHtml } from "./overlay-view";
import "./overlay.css";
import { wear } from "./themes";

interface Page extends Look {
  view: OverlayView | null;
  theme: Theme;
  animations: boolean;
  opacity: number;
  currency: Currency;
}

const root = $("#ov");
let page: Page | null = null;
let received = 0;
let height = 0;

/** What is left to drag when a map has nothing to tell yet. */
const LEAST = 60;

function draw(): void {
  if (!page) return;
  morph(root, panelHtml(page.view, (performance.now() - received) / 1000, page));
  const next = Math.max(LEAST, root.querySelector<HTMLElement>(".panel")?.offsetHeight ?? 0);
  if (next !== height) {
    height = next;
    void invoke("overlay_height", { height });
  }
}

root.classList.add("alone");
watchMissingPictures();
await listen<Page>("overlay", ({ payload }) => {
  page = payload;
  received = performance.now();
  setCurrency(page.currency);
  const html = document.documentElement;
  wear(page.theme);
  html.classList.toggle("still", !page.animations);
  html.classList.toggle("moving", page.moving);
  root.style.opacity = String(page.moving ? 1 : page.opacity);
  draw();
});
setInterval(draw, 400);
document.addEventListener("pointerdown", (e) => {
  if (page?.moving && e.button === 0) void getCurrentWindow().startDragging();
});
await invoke("overlay_ready");
