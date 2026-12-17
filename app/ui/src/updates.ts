// Newer versions of the program: what is known, and the message that offers one.
import { esc } from "./format";
import { button } from "./kit";

interface News {
  version: string;
  /** One entry per line. */
  notes: string;
}

export type Update =
  | { kind: "idle" | "checking" | "newest" }
  | ({ kind: "found" } & News)
  | ({ kind: "loading"; percent: number | null } & News)
  /** With `version`, the download failed; without it, the check. */
  | ({ kind: "failed"; text: string } & Partial<News>);

export class Updates {
  now: Update = { kind: "idle" };
  /** The message in the middle of the window is open. */
  asking = false;

  constructor(private call: <T>(name: string) => Promise<T>, private redraw: () => void) {}

  private set(now: Update, asking = this.asking) {
    [this.now, this.asking] = [now, asking];
    this.redraw();
  }

  /** `quiet`: the player did not ask, so a check that fails is kept to itself. */
  async check(quiet = false): Promise<void> {
    if (this.now.kind === "checking" || this.now.kind === "loading") return;
    this.set({ kind: "checking" });
    try {
      const news = await this.call<News | null>("check_update");
      this.set(news ? { kind: "found", ...news } : { kind: "newest" }, !!news);
    } catch (e) {
      this.set(quiet ? { kind: "idle" } : { kind: "failed", text: String(e) });
    }
  }

  /** The quiet check; not once there is something the player knows of already. */
  async look(): Promise<void> {
    if (!("version" in this.now)) await this.check(true);
  }

  /** When it works the program ends here and the new version starts. */
  async install(): Promise<void> {
    const { now } = this;
    if (!("version" in now) || !now.version || now.kind === "loading") return;
    const news = { version: now.version, notes: now.notes ?? "" };
    this.set({ kind: "loading", percent: null, ...news }, true);
    try {
      await this.call("install_update");
    } catch (e) {
      this.set({ kind: "failed", text: String(e), ...news });
    }
  }

  progress(percent: number | null): void {
    if (this.now.kind === "loading") this.set({ ...this.now, percent });
  }

  /** Opens the message again, or puts it away; not while the new version is on its way. */
  ask(open: boolean): void {
    if (this.now.kind !== "loading") this.set(this.now, open && "version" in this.now);
  }
}

const changes = (notes: string) => {
  const lines = notes.split(/\r?\n/).map((l) => l.replace(/^\s*[-*]\s+/, "").trim()).filter(Boolean);
  return lines.length ? `<ul>${lines.map((l) => `<li>${esc(l)}</li>`).join("")}</ul>` : "";
};

/** The message itself; empty while there is nothing to offer. */
export function updateMessage(u: Update): string {
  if (!("version" in u) || !u.version) return "";
  const head = `<h2>Version ${esc(u.version)} is available</h2>`;
  if (u.kind === "loading") {
    const { percent } = u;
    return `${head}<p>${percent === 100 ? "Installing. The tracker starts again by itself." : "Downloading. The tracker closes and starts again by itself."}</p>
      <progress max="100"${percent === null ? "" : ` value="${percent}"`} aria-label="Download"></progress>`;
  }
  const failed = u.kind === "failed";
  return `${head}${failed ? `<p class="bad">${esc(u.text)}</p>` : `<p>The tracker closes for a moment and starts again. Your sessions and settings stay.</p>${changes(u.notes ?? "")}`}
    <div class="row">${button("update", failed ? "Try again" : "Update now", "forged")}${button("update-later", "Later", "quiet")}</div>`;
}

/** Under "Version" in the settings. */
export const updateLine = (u: Update): string => {
  switch (u.kind) {
    case "idle": return "";
    case "checking": return "Looking for a newer version";
    case "newest": return "This is the newest version";
    case "failed": return esc(u.text);
    default: return `Version ${esc(u.version)} is available`;
  }
};
