import type { Currency } from "./api";

const number = (x: number, digits: number) =>
  x.toLocaleString("en-US", { minimumFractionDigits: digits, maximumFractionDigits: digits });

let currency: Currency = "auto";
/** What every value is written in from now on. */
export const setCurrency = (c: Currency) => void (currency = c);

/** Whether this much is written in Divine Orbs. */
export const inDivine = (chaos: number, divine: number | null): divine is number =>
  !!divine && currency !== "chaos" && (currency === "divine" || chaos >= divine);

const divines = (v: number) => (v > 0 && v < 0.01 ? "<0.01" : number(v, v >= 99.95 || v === 0 ? 0 : v < 1 ? 2 : 1));

/** From 1 Divine Orb up in div, below in c, unless the settings say otherwise. */
export function money(chaos: number | null, divine: number | null): string {
  if (chaos === null) return "No price";
  if (inDivine(chaos, divine)) return `${divines(chaos / divine)} div`;
  if (chaos > 0 && chaos < 0.05) return "<0.1 c";
  return `${number(chaos, chaos === 0 || chaos >= 9.95 ? 0 : 1)} c`;
}

/** A gain or a loss: +1.2 div, −27 c. */
export const signed = (chaos: number, divine: number | null) => `${chaos < 0 ? "\u2212" : "+"}${money(Math.abs(chaos), divine)}`;

/** The same for an axis: 75k div. */
export function short(chaos: number, divine: number | null): string {
  const [v, unit] = inDivine(chaos, divine) ? [chaos / divine, "div"] : [chaos, "c"];
  if (v < 10_000) return `${number(v, v >= 10 || Number.isInteger(v) ? 0 : 1)} ${unit}`;
  const k = v >= 1e6 ? [v / 1e6, "M"] as const : [v / 1000, "k"] as const;
  return `${number(k[0], k[0] >= 10 || Number.isInteger(k[0]) ? 0 : 1)}${k[1]} ${unit}`;
}

/** A large total: its number and the orb to show beside it. */
export function total(chaos: number | null, divine: number | null): { text: string; orb: "div" | "c" | null } {
  if (chaos === null) return { text: "No price", orb: null };
  return inDivine(chaos, divine) ? { text: divines(chaos / divine), orb: "div" } : { text: number(chaos, 0), orb: "c" };
}

export const count = (n: number) => n.toLocaleString("en-US");
export const percent = (part: number) => (part > 0 && part < 0.01 ? "<1%" : `${Math.round(part * 100)}%`);
/** +12% or -8% */
export const change = (now: number, before: number): string | null =>
  before > 0 ? `${now >= before ? "+" : "\u2212"}${number(Math.abs(now / before - 1) * 100, 0)}%` : null;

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

/** 18:20 */
export const time = (t: number) => new Date(t).toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });
/** 17 Dec */
export const day = (t: number) => new Date(t).toLocaleDateString("en-GB", { day: "numeric", month: "short" });

/** A session's date: "Yesterday, 18:20". */
export function when(t: number, now = Date.now()): string {
  const date = new Date(t);
  const midnight = (ms: number) => new Date(ms).setHours(0, 0, 0, 0);
  const days = Math.round((midnight(now) - midnight(t)) / 86_400_000);
  const weekday = date.toLocaleDateString("en-GB", { weekday: "long" });
  if (days <= 0) return `Today, ${time(t)}`;
  if (days === 1) return `Yesterday, ${time(t)}`;
  if (days < 7) return `${weekday}, ${time(t)}`;
  if (date.getFullYear() === new Date(now).getFullYear()) return `${weekday} ${day(t)}, ${time(t)}`;
  return `${day(t)} ${date.getFullYear()}, ${time(t)}`;
}

export const plural = (n: number, one: string, many = `${one}s`) => `${n.toLocaleString("en-US")} ${n === 1 ? one : many}`;

const MARKUP: Record<string, string> = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" };
export const esc = (text: string) => text.replace(/[&<>"']/g, (c) => MARKUP[c]!);
