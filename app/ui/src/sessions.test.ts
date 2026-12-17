import { expect, test } from "vitest";
import type { HistoryRow } from "./api";
import { drop, map, view } from "./fake";
import { carried, numbersOf, rowOf, startedText, stats, trend } from "./sessions";

test("when a session began reads as a sentence", () => {
  const at = (day: number, hour: number) => new Date(2026, 11, day, hour, 5).getTime();
  const now = at(17, 21);
  expect([at(17, 18), at(16, 18), at(15, 18)].map((t) => startedText(t, now))).toEqual(["Started at 18:05", "Started yesterday, 18:05", "Started Tuesday, 18:05"]);
});

test("sessions of days with another Divine Orb price are put on one scale", () => {
  const row = (chaos: number, divine: number | null) => ({ chaos, divine, perHour: chaos, bars: [chaos], split: [chaos] }) as HistoryRow;
  const [now, before, unknown] = carried([row(200, 200), row(100, 100), row(50, null)]);
  expect(now!.chaos).toBe(200);
  // One Divine Orb then is one Divine Orb now.
  expect([before!.chaos, before!.perHour, before!.bars, before!.split, before!.divine]).toEqual([200, 200, [200], [200], 200]);
  expect(unknown!.chaos).toBe(50);
  expect(carried([{ chaos: null, divine: 100 }, { chaos: null, divine: 50 }]).map((r) => r.chaos)).toEqual([null, null]);
});

test("whether the last sessions were better", () => {
  const of = (...v: (number | null)[]) => trend(v.map((perHour) => ({ perHour })));
  expect(of(100)).toBe("");
  expect(of(100, 150)).toBe("The last session earned <b>50% more</b> per hour than the one before.");
  expect(of(100, null, 50)).toContain("50% less");
  expect(of(1, 1, 100, 100, 100, 101, 102, 103)).toContain("about as much");
  expect(of(0, 10)).toBe("");
});

test("the numbers of a session, and none made up", () => {
  const s = { ...view, maps: [map(1, 60, [drop("a", 5, 10), drop("b", 1, null)]), map(2, 120, [], { completed: false, live: true })], chaos: 10, divine: null, perHour: null };
  const n = numbersOf(s);
  expect([n.maps, n.completed, n.items, n.live]).toEqual([2, 1, 2, true]);
  const text = stats(n).map((x) => x.value + (x.note ?? ""));
  expect(text[1]).toBe("21 completed");
  expect(text[2]).toBe("5.0 c");
  expect(text[3]).toBe("after 10 min");
  expect(stats({ ...n, chaos: null })[2]!.value).toBe("No price");
  expect(rowOf(s).split[0]).toBe(10);
});
