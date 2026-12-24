import { expect, test } from "vitest";
import type { AppState } from "./api";
import { notice, question, setUp } from "./notices";

const text = (html: string) => {
  const el = document.createElement("div");
  el.innerHTML = html.replace(/<\//g, " </");
  return el.textContent!.replace(/\s+/g, " ").trim();
};
const state: AppState = { setup: { kind: "ready" }, session: null, lastSaved: null, notice: null, stash: null, art: 1, noNewPrices: null };

test("what the window says before LocalExile is found", () => {
  expect(text(setUp({ ...state, setup: { kind: "needsFolder" } }))).toBe("Where is LocalExile? Choose the folder that holds Client and data. Choose folder");
  expect(text(setUp({ ...state, setup: { kind: "needsFolder" } }, "missingClientDb"))).toContain(
    "This folder has no data\\client.db. Start LocalExile once, then choose it again.",
  );
  expect(text(setUp({ ...state, setup: { kind: "needsFolder" } }, "missingClient"))).toContain("This folder has no Client\\Bundles2.");
  expect(text(setUp({ ...state, setup: { kind: "failed", text: "a < b" } }))).toBe("LocalExile could not be read a < b Choose folder");
});

test("notices", () => {
  expect(text(notice({ kind: "modNotRunning" }))).toBe("The tracker mod is not running Install Vaalforged Tracker in Waypoint, then restart LocalExile.");
  expect(text(notice({ kind: "noPrices" }))).toBe("Prices are on their way from GGG. The first ones take about a minute.");
  expect(text(notice({ kind: "noPrices" }, "it <b>"))).toBe("No prices: GGG publishes them, but it <b>.");
  expect(text(notice({ kind: "problem", text: "a < b" }))).toBe("a < b");
});

test("the question after a long break", () => {
  expect(text(question(5))).toBe("Your last map was 5 hours ago. Continue that session Keep the new one");
});
