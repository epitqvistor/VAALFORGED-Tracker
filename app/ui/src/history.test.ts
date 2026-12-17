import { beforeEach, expect, test, vi } from "vitest";
import history from "../../../fixtures/views/history.json";
import session from "../../../fixtures/views/session.json";
import type { HistoryRow, SessionView } from "./api";
import { renderHistory, SavedSession } from "./history";

const view = session as unknown as SessionView;
const rows = history as unknown as HistoryRow[];

let root: HTMLElement;
let calls: [string, unknown][];
let gone: ReturnType<typeof vi.fn<() => void>>;
let saved: SavedSession;
beforeEach(() => {
  root = document.createElement("div");
  calls = [];
  gone = vi.fn<() => void>();
  const call = async (name: string, args: unknown) => void calls.push([name, args]);
  saved = new SavedSession({ ...view, running: false }, root, call, gone);
  saved.draw();
});
const click = (what: string) => saved.act(what, root.querySelector<HTMLElement>(`[data-do="${what}"]`)!);

test("delete needs the second click", async () => {
  await click("delete");
  expect(calls).toEqual([]);
  expect(root.textContent).toContain("Delete this session? This cannot be undone.");
  await click("keep");
  expect(root.textContent).not.toContain("cannot be undone");
  await click("delete");
  await click("delete-now");
  expect(calls).toEqual([["delete_session", { id: view.id }]]);
  expect(gone).toHaveBeenCalledOnce();
});

test("rename trims and blank restores the date", async () => {
  const name = async (text: string) => {
    await click("rename");
    root.querySelector("input")!.value = text;
    await click("save-name");
  };
  await name("  Deli run  ");
  expect(calls).toEqual([["rename_session", { id: view.id, name: "Deli run" }]]);
  expect(root.querySelector("h1")!.textContent).toBe("Deli run");
  await name("   ");
  expect(calls[1]).toEqual(["rename_session", { id: view.id, name: "" }]);
  expect(root.querySelector("h1")!.textContent).toMatch(/\d\d:\d\d$/);
});

test("escape leaves the name as it was", async () => {
  await click("rename");
  root.querySelector("input")!.value = "other";
  expect(saved.escape()).toBe(true);
  expect(calls).toEqual([]);
  expect(root.querySelector("input")).toBeNull();
  expect(saved.escape()).toBe(false);
});

test("every saved session is a row, and none says so", () => {
  renderHistory(root, rows);
  expect(root.querySelectorAll(".ses").length).toBe(rows.length);
  expect(root.innerHTML).not.toMatch(/undefined|NaN|null/);
  renderHistory(root, []);
  expect(root.textContent).toContain("No saved sessions yet. A session is saved when you end it.");
});

test("a session without any price says so and adds nothing to the total", () => {
  const unpriced = { ...rows[0]!, id: 99, chaos: null, divine: null, perHour: null, best: null };
  renderHistory(root, [unpriced]);
  expect(root.querySelector(".hh")!.textContent).toContain("No price in total");
  expect(root.querySelector(".tot")!.textContent).toBe("No price");
  renderHistory(root, [rows[0]!]);
  const alone = root.querySelector(".hh b:last-of-type")!.textContent;
  renderHistory(root, [rows[0]!, unpriced]);
  expect(root.querySelector(".hh b:last-of-type")!.textContent).toBe(alone);
});
