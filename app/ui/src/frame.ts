// The window itself: its size, its buttons, dragging and the frame's edges.
import { getCurrentWindow } from "@tauri-apps/api/window";

const me = getCurrentWindow();
type Edge = Parameters<typeof me.startResizeDragging>[0];

/** How large the frame is drawn; low windows keep more room for the page. The same as in src-tauri/src/shape.rs. */
export const frameScale = (height: number) => Math.min(1, Math.max(0.72, height / 1004));

export const windowButtons = (settings: boolean) => `
  <button data-do="go" data-id="settings" aria-label="Settings" title="Settings"${settings ? ' aria-current="page"' : ""}><svg width="18" height="18" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5"><circle cx="9" cy="9" r="2.6"/><path d="M9 1.2v2.6M9 14.2v2.6M1.2 9h2.6M14.2 9h2.6M3.5 3.5l1.8 1.8M12.7 12.7l1.8 1.8M14.5 3.5l-1.8 1.8M5.3 12.7l-1.8 1.8"/><circle cx="9" cy="9" r="5.2"/></svg></button>
  <button data-do="minimise" aria-label="Minimise" title="Minimise"><svg width="14" height="14"><path d="M1 8H13" stroke="currentColor" stroke-width="1.5"/></svg></button>
  <button data-do="maximise" aria-label="Maximise" title="Maximise"><svg width="14" height="14"><path d="M2 2H12V12H2Z" fill="none" stroke="currentColor" stroke-width="1.5"/></svg></button>
  <button data-do="close" aria-label="Close" title="Close"><svg width="14" height="14"><path d="M2 2L12 12M12 2L2 12" stroke="currentColor" stroke-width="1.5"/></svg></button>`;

export const windowActions: Record<string, () => void> = {
  minimise: () => void me.minimize(),
  maximise: () => void me.toggleMaximize(),
  close: () => void me.close(),
};

export function setUpFrame(onResize: () => void): void {
  const fit = async () => {
    document.documentElement.classList.toggle("max", await me.isMaximized());
    document.documentElement.style.setProperty("--f", frameScale(innerHeight).toFixed(4));
    onResize();
  };
  addEventListener("resize", () => void fit());
  void fit();

  document.addEventListener("pointerdown", (e) => {
    const on = e.target as Element;
    if (e.button !== 0) return;
    const edge = on.closest<HTMLElement>("[data-grip]")?.dataset.grip;
    if (edge) void me.startResizeDragging(edge as Edge);
    else if (on.closest("#top") && !on.closest("button")) {
      if (e.detail === 2) void me.toggleMaximize();
      else void me.startDragging();
    }
  });
}
