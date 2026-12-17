// One tooltip for the whole window: whatever carries `data-tip` says it at the pointer, or beside itself on focus.
import { $ } from "./dom";

/** Gives back what to call after a redraw: what the tooltip spoke of may be gone or say something else now. */
export function startTips(shell: HTMLElement): () => void {
  const box = $("#tip");
  let on: HTMLElement | null = null;

  const hide = () => {
    on = null;
    box.hidden = true;
  };
  const place = (x: number, y: number) => {
    const [w, h] = [box.offsetWidth, box.offsetHeight];
    const area = shell.getBoundingClientRect();
    const left = Math.min(Math.max(x - area.left + 14, 4), area.width - w - 4);
    const above = y - area.top - h - 12;
    box.style.translate = `${left}px ${above < 4 ? y - area.top + 20 : above}px`;
  };
  const show = (el: HTMLElement | null) => {
    if (!el?.dataset.tip) return hide();
    if (el !== on || box.textContent !== el.dataset.tip) box.textContent = el.dataset.tip;
    on = el;
    box.hidden = false;
  };

  shell.addEventListener("pointermove", (e) => {
    show((e.target as Element).closest<HTMLElement>("[data-tip]"));
    if (on) place(e.clientX, e.clientY);
  });
  shell.addEventListener("pointerleave", hide);
  shell.addEventListener("scroll", hide, true);
  shell.addEventListener("focusin", (e) => {
    const el = (e.target as Element).closest<HTMLElement>("[data-tip]");
    if (!el?.matches(":focus-visible")) return;
    show(el);
    const r = el.getBoundingClientRect();
    place(r.left, r.top);
  });
  shell.addEventListener("focusout", hide);
  return () => {
    if (on) show(on.isConnected ? on : null);
  };
}
