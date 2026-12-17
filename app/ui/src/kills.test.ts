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
  return [...el.querySelectorAll("header, tr")].map((r) => [...r.children].map((c) => [...(c.matches("div") ? c.children : [c])].map((x) => x.textContent).join(" ")).join(" ").replace(/\s+/g, " "));
};

test("kills by rarity, of the map and of the session", () => {
  expect(rows(view)).toEqual(["57 this map 1,058 session", "Killed Map Session", "Normal 41 1,041", "Magic 12 12", "Rare 3 3", "Boss 1 2"]);
});

test("between maps only the session has a count", () => {
  expect(rows({ ...view, inMap: false, tally: view.session.tally }).slice(0, 3)).toEqual(["– this map 1,058 session", "Killed Map Session", "Normal – 1,041"]);
});

test("nothing without a count, except to drag it", () => {
  expect(rows({ ...view, tally: null, session: { ...view.session, tally: null } })).toEqual([]);
  expect(rows(null)).toEqual([]);
  expect(rows(null, true)).toHaveLength(6);
});
