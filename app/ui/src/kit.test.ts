import { lootColumns } from "./pages/session";
import { expect, test } from "vitest";
import { drop } from "./fake";
import { CATEGORIES, type Column, merged, PAGE, resort, sorted, splitOf, table, value } from "./kit";

interface Row { id: number; name: string; worth: number | null }
const cols: Column<Row>[] = [
  { key: "name", label: "Name", by: (r) => r.name, cell: (r) => r.name },
  { key: "worth", label: "Worth", num: true, by: (r) => r.worth, cell: (r) => String(r.worth) },
];
const rows: Row[] = [{ id: 1, name: "b", worth: 5 }, { id: 2, name: "a", worth: null }, { id: 3, name: "c", worth: 9 }];

test("rows without a value come last whichever way it is sorted", () => {
  expect(sorted(rows, cols, { key: "worth", down: true }).map((r) => r.id)).toEqual([3, 1, 2]);
  expect(sorted(rows, cols, { key: "worth", down: false }).map((r) => r.id)).toEqual([1, 3, 2]);
  expect(sorted(rows, cols, { key: "name", down: false }).map((r) => r.id)).toEqual([2, 1, 3]);
});

test("a second click turns the order round", () => {
  expect(resort({ key: "name", down: false }, "worth", true)).toEqual({ key: "worth", down: true });
  expect(resort({ key: "worth", down: true }, "worth", true)).toEqual({ key: "worth", down: false });
});

test("a long table draws a part and says how much is left", () => {
  const many = Array.from({ length: PAGE + 30 }, (_, id) => ({ id, name: "n", worth: id }));
  const el = document.createElement("div");
  el.innerHTML = table({ id: "t", columns: cols, rows: many, key: (r) => r.id });
  expect(el.querySelectorAll("tbody tr").length).toBe(PAGE);
  expect(el.querySelector(".more")!.textContent).toContain("30 left");
  el.innerHTML = table({ id: "t", columns: cols, rows: [], key: (r) => r.id, none: "Nothing here" });
  expect(el.textContent).toContain("Nothing here");
});

test("the same items are one entry, dearest first, and keep apart by rarity", () => {
  const all = merged([drop("Chaos Orb", 2, 2), drop("Divine Orb", 1, 368), drop("Chaos Orb", 3, 3), drop("Ring", 1, null), drop("Ring", 1, null, { rarity: "rare" })]);
  expect(all.map((d) => [d.name, d.count, d.chaos])).toEqual([["Divine Orb", 1, 368], ["Chaos Orb", 5, 5], ["Ring", 1, null], ["Ring", 1, null]]);
});

test("what has no price is never written as a number", () => {
  expect(value(5, null, "market")).toMatch(/>5\.0 c</);
  expect(value(5, null, "older")).toContain("≈");
  expect(value(null, 368, "unpriced")).toContain("No price");
  expect(value(null, 368, "untraded")).toContain("Not traded");
  expect(value(null, 368, "untraded")).not.toMatch(/>[\d.]+ c</);
});

test("value by category, in their order", () => {
  const split = splitOf([drop("a", 1, 5), drop("b", 1, 7, { category: "scarab" }), drop("c", 1, null, { category: "unique" })]);
  expect(split).toEqual([5, 7, 0, 0, 0, 0, 0]);
  expect(split.length).toBe(CATEGORIES.length);
});

test("one of them costs what the priced ones cost, not less for those without a price", () => {
  const [orbs] = merged([drop("Exalted Orb", 3, null), drop("Exalted Orb", 1, 12)]);
  const each = lootColumns(null, { map: false, t: false }).find((c) => c.key === "each")!;
  expect([orbs!.count, orbs!.chaos]).toEqual([4, 12]);
  expect(each.cell({ ...orbs!, map: "", n: 0 })).toBe("12 c");
});
