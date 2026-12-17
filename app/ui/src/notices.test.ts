import { expect, test } from "vitest";
import type { AppState, HistoryRow } from "./api";
import { idle, notice, question } from "./notices";

const text = (html: string) => {
  const el = document.createElement("div");
  el.innerHTML = html.replace(/<\//g, " </");
  return el.textContent!.replace(/\s+/g, " ").trim();
};
const state: AppState = { setup: { kind: "ready" }, session: null, lastSaved: null, notice: null, art: 1 };
const last = { maps: 8, chaos: 6.2 * 368, divine: 368 } as HistoryRow;

test("what an empty window says", () => {
  expect(text(idle({ ...state, setup: { kind: "needsFolder" } }))).toBe("Where is LocalExile? Choose the folder that holds Client and data. Choose folder");
  expect(text(idle({ ...state, setup: { kind: "needsFolder" } }, "missingClientDb"))).toContain(
    "This folder has no data\\client.db. Start LocalExile once, then choose it again.",
  );
  expect(text(idle({ ...state, setup: { kind: "needsFolder" } }, "missingClient"))).toContain("This folder has no Client\\Bundles2.");
  expect(text(idle(state))).toBe("No session running Open a map to start your first session, or start one now. Start session");
  expect(text(idle({ ...state, lastSaved: last }))).toBe("No session running Your last one is saved in History: 8 maps, 6.2 div. Start session");
});

test("notices", () => {
  expect(text(notice({ kind: "modNotRunning" }))).toBe("The tracker mod is not running Install Vaalforged Tracker in Waypoint, then restart LocalExile.");
  expect(text(notice({ kind: "noPrices" }))).toBe("No prices: turn on the Live Economy mod to see values.");
  expect(text(notice({ kind: "problem", text: "a < b" }))).toBe("a < b");
});

test("the question after a long break", () => {
  expect(text(question(5))).toBe("Your last map was 5 hours ago. Continue that session Keep the new one");
});
