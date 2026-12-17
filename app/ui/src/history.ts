import type { HistoryRow, SessionView } from "./api";
import { icon, morph } from "./dom";
import { duration, esc, money, plural } from "./format";
import { dearest, renderSession, title } from "./session";

export function renderHistory(root: HTMLElement, rows: HistoryRow[]): void {
  const maps = rows.reduce((sum, r) => sum + r.maps, 0);
  // Each session keeps the worth of a Divine Orb it had, so they are added up in those.
  const today = rows.find((r) => r.divine)?.divine ?? null;
  const priced = rows.filter((r) => r.chaos !== null);
  const sum = priced.reduce((all, r) => all + (r.divine && today ? (r.chaos! / r.divine) * today : r.chaos!), 0);
  const worth = priced.length ? sum : null;
  const head = rows.length
    ? `<p><b>${rows.length.toLocaleString("en-US")}</b> ${rows.length === 1 ? "session" : "sessions"}, <b>${maps.toLocaleString("en-US")}</b> ${maps === 1 ? "map" : "maps"}, <b>${money(worth, today)}</b> in total</p>`
    : `<p>No saved sessions yet. A session is saved when you end it.</p>`;
  morph(root, `<section class="hh" data-k="hh"><h1 class="sc">Session history</h1>${head}</section><div class="hist" data-k="hist">${rows.map(row).join("")}</div>`);
}

function row(r: HistoryRow): string {
  const most = Math.max(...r.bars, 1);
  const bars = r.bars.map((c) => `<i style="height:${Math.round(Math.sqrt(c / most) * 100)}%"></i>`).join("");
  const name = title(r);
  return `<button class="ses" data-k="${r.id}" data-do="open">
    <span class="b">${r.best ? icon(r.best) : ""}</span>
    <span class="name"><strong title="${esc(name)}">${esc(name)}</strong><small>${plural(r.maps, "map")} in ${duration(r.seconds)}</small></span>
    <span class="bars" style="gap:${r.bars.length > 150 ? 0 : r.bars.length > 50 ? 1 : 3}px" aria-hidden="true">${bars}</span>
    <span class="r">${r.perHour === null ? "" : `<strong>${money(r.perHour, r.divine)}</strong><small>per hour</small>`}</span>
    <span class="r tot"><strong>${money(r.chaos, r.divine)}</strong></span></button>`;
}

/** A saved session on screen, where it can be renamed and deleted. */
export class SavedSession {
  chosen: number;
  private mode: "look" | "rename" | "delete" = "look";

  constructor(
    private view: SessionView,
    private root: HTMLElement,
    private call: (name: string, args: Record<string, unknown>) => Promise<unknown>,
    private gone: () => void,
  ) {
    this.chosen = dearest(view) ?? 0;
  }

  draw(): void {
    const actions = {
      look: `<div class="row"><button class="cta short" data-do="rename">Rename</button><button class="cta short" data-do="delete">Delete</button></div>`,
      rename: `<div class="row"><button class="cta short" data-do="save-name">Save name</button><button class="cta short" data-do="keep">Cancel</button></div>`,
      delete: `<div class="row"><button class="cta short" data-do="delete-now">Delete session</button><button class="cta short" data-do="keep">Keep</button></div>`,
    }[this.mode];
    const heading =
      this.mode === "rename"
        ? `<input class="rename" data-k="rename" maxlength="60" aria-label="Name of this session" placeholder="${esc(title({ ...this.view, name: null }))}" value="${esc(this.view.name ?? "")}">`
        : undefined;
    const asks = this.mode === "delete" ? "Delete this session? This cannot be undone." : undefined;
    renderSession(this.root, this.view, this.chosen, { actions, heading, asks });
  }

  /** Runs a button of this page; tells whether it was one. */
  async act(what: string, button: HTMLElement): Promise<boolean> {
    const { id } = this.view;
    switch (what) {
      case "map":
        this.chosen = Number(button.dataset.k);
        break;
      case "rename":
      case "delete":
        this.mode = what;
        break;
      case "keep":
        this.mode = "look";
        break;
      case "save-name": {
        const name = this.root.querySelector<HTMLInputElement>(".rename")!.value.trim();
        await this.call("rename_session", { id, name });
        this.view = { ...this.view, name: name || null };
        this.mode = "look";
        break;
      }
      case "delete-now":
        await this.call("delete_session", { id });
        this.gone();
        return true;
      default:
        return false;
    }
    this.draw();
    if (what === "rename") this.root.querySelector<HTMLInputElement>(".rename")!.select();
    if (what === "delete") this.root.querySelector<HTMLElement>('[data-do="keep"]')!.focus();
    if (what === "keep" || what === "save-name") this.root.querySelector<HTMLElement>('[data-do="rename"]')!.focus();
    return true;
  }

  /** Steps back out of renaming or deleting; `false` when there was nothing to leave. */
  escape(): boolean {
    if (this.mode === "look") return false;
    this.mode = "look";
    this.draw();
    return true;
  }
}
