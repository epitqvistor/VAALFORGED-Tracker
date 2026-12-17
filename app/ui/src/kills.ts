import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { OverlayView, Theme } from "./api";
import "./base.css";
import { $, morph } from "./dom";
import { killsHtml } from "./kills-view";
import "./overlay.css";

const root = $("#ov");
let moving = false;

await listen<{ view: OverlayView | null; theme: Theme; animations: boolean; opacity: number; moving: boolean }>("overlay", ({ payload: page }) => {
  moving = page.moving;
  const html = document.documentElement;
  html.classList.toggle("stars", page.theme === "stars");
  html.classList.toggle("still", !page.animations);
  html.classList.toggle("moving", moving);
  root.style.opacity = String(moving ? 1 : page.opacity);
  morph(root, killsHtml(page.view, moving));
});
document.addEventListener("pointerdown", (e) => {
  if (moving && e.button === 0) void getCurrentWindow().startDragging();
});
await invoke("overlay_ready");
