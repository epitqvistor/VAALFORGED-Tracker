import { expect, test } from "vitest";
import type { Cost, RunView } from "./api";
import { comparable, finding, groups, profitOf, spentOn } from "./profit";

const cost = (name: string, count: number, chaos: number | null, rolling = false, worth: Cost["worth"] = chaos === null ? "untraded" : "market"): Cost => ({
  base: `B/${name}`, name, icon: null, category: "currency", count, chaos, worth, rolling,
});
const run = (chaos: number | null, mods: string[], more: Partial<RunView> = {}) =>
  ({
    live: false, seconds: 120, chaos, cost: 10, costs: [],
    opened: { quantity: 90, itemRarity: 40, packSize: 30, map: { name: "Map (Tier 16)", rarity: "rare", quality: 20, qualityOf: null, corrupted: false }, mods }, ...more,
  }) as unknown as RunView;
const times = (n: number, of: () => RunView) => Array.from({ length: n }, of);

test("no profit without a price on both sides", () => {
  expect(profitOf({ chaos: 30, cost: 40 })).toBe(-10);
  expect(profitOf({ chaos: null, cost: 40 })).toBeNull();
  expect(profitOf({ chaos: 30, cost: null })).toBeNull();
});

test("orbs of all maps are one line, apart from those put into the device", () => {
  const spent = spentOn([{ costs: [cost("Chaos", 4, 4, true), cost("Map", 1, null)] }, { costs: [cost("Chaos", 2, 2, true, "older"), cost("Chaos", 1, 1), cost("Map", 1, null)] }]);
  expect(spent.map((c) => [c.name, c.count, c.chaos, c.rolling, c.worth])).toEqual([
    ["Chaos", 6, 6, true, "older"], ["Chaos", 1, 1, false, "market"], ["Map", 2, null, false, "untraded"],
  ]);
});

test("tiers of a modifier are one group, and it is held against all the other maps", () => {
  const runs = [...times(3, () => run(110, ["40% more Monster Life"])), ...times(2, () => run(110, ["50% more Monster Life"])), ...times(5, () => run(30, ["Other"]))];
  const [life, other] = groups(runs, "mods");
  expect(life).toMatchObject({ label: "#% more Monster Life", runs: 5, cost: 10, chaos: 110, profit: 100, perHour: 3000, ahead: 80, sure: true });
  expect(other).toMatchObject({ profit: 20, ahead: -80 });
  expect(finding([life!, other!], null)).toBe("<b>#% more Monster Life</b>: 5 runs left <b>80 c</b> more each than the other maps.");
});

test("a few maps prove nothing, and what every map has is compared with nothing", () => {
  const all = groups([run(500, ["Rare one", "Everywhere"]), ...times(6, () => run(20, ["Everywhere"]))], "mods");
  expect(all[0]!.sure).toBe(false);
  expect(all[1]).toMatchObject({ ahead: null, sure: false });
  expect(finding(all, null)).toContain("may be chance");
});

test("a difference within the luck of single drops is not called one", () => {
  const lucky = [20, 25, 18, 22, 900, 24].map((c) => run(c, ["Lucky"]));
  const [g] = groups([...lucky, ...[30, 21, 400, 19, 26, 23].map((c) => run(c, ["Other"]))], "mods");
  expect(g!.ahead).toBeGreaterThan(50);
  expect(g!.sure).toBe(false);
});

test("only finished maps with a cost and a value are compared", () => {
  expect(comparable([run(1, []), run(null, []), run(1, [], { live: true }), run(1, [], { cost: null, opened: null })])).toHaveLength(1);
});

test("the other ways to group", () => {
  const one = [run(50, [], { costs: [cost("Scarab", 2, 9), cost("Chaos", 1, 1, true), { ...cost("Map (Tier 16)", 1, null), base: "Metadata/Items/Maps/MapKeyTier16" }] })];
  const labels = (["quantity", "rarity", "pack", "quality", "kind", "extras"] as const).map((way) => groups(one, way).map((g) => g.label).join());
  expect(labels).toEqual(["80 to 99%", "40 to 59%", "30 to 39%", "20% quality", "Rare Map (Tier 16)", "Scarab"]);
  expect(groups([run(50, [])], "extras")[0]!.label).toBe("Nothing added");
});
