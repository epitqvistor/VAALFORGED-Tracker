import { describe, expect, test } from "vitest";
import { clock, duration, esc, money, total, when } from "./format";

test("money", () => {
  expect(money(900.1, 368.4)).toBe("2.4 div");
  expect(money(368.4, 368.4)).toBe("1.0 div");
  expect(money(368.3, 368.4)).toBe("368 c");
  expect(money(6.497, 368.4)).toBe("6.5 c");
  expect(money(500, null)).toBe("500 c");
  expect(money(12345 * 368.4, 368.4)).toBe("12,345.0 div");
  expect(money(9.97, 368.4)).toBe("10 c");
  expect(money(0, 368.4)).toBe("0 c");
  expect(money(0.04, 368.4)).toBe("<0.1 c");
  expect(money(null, 368.4)).toBe("No price");
});

test("a total changes to Divine Orbs at one of them", () => {
  expect(total(14, 368.4)).toEqual({ text: "14", orb: "c" });
  expect(total(736.8, 368.4)).toEqual({ text: "2.0", orb: "div" });
  expect(total(500, null)).toEqual({ text: "500", orb: "c" });
  expect(total(null, null)).toEqual({ text: "No price", orb: null });
});

test("clock and duration", () => {
  expect(clock(702)).toBe("11:42");
  expect(clock(3725)).toBe("1:02:05");
  expect(clock(0)).toBe("0:00");
  expect(clock(59.9)).toBe("0:59");
  expect(duration(16200)).toBe("4 h 30 min");
  expect(duration(3600)).toBe("1 h 0 min");
  expect(duration(300)).toBe("5 min");
  expect(duration(20)).toBe("under 1 min");
});

describe("when", () => {
  const now = new Date(2026, 11, 17, 21, 0).getTime();
  const at = (...a: [number, number, number, number, number]) => when(new Date(...a).getTime(), now);
  test("near days by name", () => {
    expect(at(2026, 11, 17, 0, 5)).toBe("Today, 00:05");
    expect(at(2026, 11, 16, 23, 59)).toBe("Yesterday, 23:59");
    expect(at(2026, 11, 15, 20, 5)).toBe("Tuesday, 20:05");
  });
  test("older ones by date", () => {
    expect(at(2026, 11, 10, 9, 0)).toBe("Thursday 10 Dec, 09:00");
    expect(at(2025, 11, 10, 9, 0)).toBe("10 Dec 2025, 09:00");
  });
});

test("names from mods cannot add markup", () => {
  expect(esc(`<img src=x onerror="a()">'&`)).toBe("&lt;img src=x onerror=&quot;a()&quot;&gt;&#39;&amp;");
});
