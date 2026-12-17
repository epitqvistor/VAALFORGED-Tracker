const number = (x: number, digits: number) =>
  x.toLocaleString("en-US", { minimumFractionDigits: digits, maximumFractionDigits: digits });

/** From 1 Divine Orb up in div, below in c. */
export function money(chaos: number | null, divine: number | null): string {
  if (chaos === null) return "No price";
  if (divine && chaos >= divine) return `${number(chaos / divine, 1)} div`;
  if (chaos > 0 && chaos < 0.05) return "<0.1 c";
  return `${number(chaos, chaos === 0 || chaos >= 9.95 ? 0 : 1)} c`;
}

/** A large total: its number and the orb to show beside it. */
export function total(chaos: number | null, divine: number | null): { text: string; orb: "div" | "c" | null } {
  if (chaos === null) return { text: "No price", orb: null };
  return divine && chaos >= divine ? { text: number(chaos / divine, 1), orb: "div" } : { text: number(chaos, 0), orb: "c" };
}

/** 11:42, or 1:02:05 from an hour up. */
export function clock(seconds: number): string {
  const s = Math.max(0, Math.floor(seconds));
  const two = (n: number) => String(n).padStart(2, "0");
  const minutes = Math.floor(s / 60);
  return s >= 3600 ? `${Math.floor(s / 3600)}:${two(minutes % 60)}:${two(s % 60)}` : `${minutes}:${two(s % 60)}`;
}

export function duration(seconds: number): string {
  if (seconds < 60) return "under 1 min";
  if (seconds < 3600) return `${Math.floor(seconds / 60)} min`;
  return `${Math.floor(seconds / 3600)} h ${Math.floor((seconds % 3600) / 60)} min`;
}

/** A session's date: "Yesterday, 18:20". */
export function when(t: number, now = Date.now()): string {
  const date = new Date(t);
  const time = date.toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });
  const midnight = (ms: number) => new Date(ms).setHours(0, 0, 0, 0);
  const days = Math.round((midnight(now) - midnight(t)) / 86_400_000);
  const weekday = date.toLocaleDateString("en-GB", { weekday: "long" });
  const day = date.toLocaleDateString("en-GB", { day: "numeric", month: "short" });
  if (days <= 0) return `Today, ${time}`;
  if (days === 1) return `Yesterday, ${time}`;
  if (days < 7) return `${weekday}, ${time}`;
  if (date.getFullYear() === new Date(now).getFullYear()) return `${weekday} ${day}, ${time}`;
  return `${day} ${date.getFullYear()}, ${time}`;
}

export const plural = (n: number, one: string, many = `${one}s`) => `${n.toLocaleString("en-US")} ${n === 1 ? one : many}`;

const MARKUP: Record<string, string> = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" };
export const esc = (text: string) => text.replace(/[&<>"']/g, (c) => MARKUP[c]!);
