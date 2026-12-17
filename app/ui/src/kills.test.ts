import { expect, test } from "vitest";
import overlay from "../../../fixtures/views/overlay.json";
import type { OverlayView } from "./api";
import { killsHtml } from "./kills-view";

const view: OverlayView = {
  ...(overlay as unknown as OverlayView), inMap: true, tally: { kills: [41, 12, 3, 1], gold: 5 },
};
view.session = { ...view.session, tally: { kills: [1041, 12, 3, 2], gold: 5 } };
const rows = (v: OverlayView | null, moving = false) => {
  const el = document.createElement("div");
  el.innerHTML = killsHtml(v, moving);
  return [...el.querySelectorAll("tr")].map((r) => [...r.children].map((c) => c.textContent).join(" "));
};

test("kills by rarity, of the map and of the session", () => {
  expect(rows(view)).toEqual(["Killed Map Session", "Normal 41 1,041", "Magic 12 12", "Rare 3 3", "Boss 1 2", "All 57 1,058"]);
});

test("between maps only the session has a count", () => {
  expect(rows({ ...view, inMap: false, tally: view.session.tally })[1]).toBe("Normal – 1,041");
});

test("nothing without a count, except to drag it", () => {
  expect(rows({ ...view, tally: null, session: { ...view.session, tally: null } })).toEqual([]);
  expect(rows(null)).toEqual([]);
  expect(rows(null, true)).toHaveLength(6);
});
