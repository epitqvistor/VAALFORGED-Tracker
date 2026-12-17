import { expect, test, vi } from "vitest";
import { Updates, updateLine, updateMessage } from "./updates";

const news = { version: "0.7.0", notes: "- Faster <maps>\r\n- Works with version 0.6.0 of the mod\n" };
const make = (call: (name: string) => Promise<unknown>) => new Updates(call as never, vi.fn());
const shown = (u: Updates) => {
  const el = document.createElement("div");
  el.innerHTML = updateMessage(u.now);
  return el;
};

test("a newer version opens the message, with what changed", async () => {
  const u = make(async () => news);
  await u.check(true);
  expect(u.asking).toBe(true);
  expect(shown(u).querySelector("h2")!.textContent).toBe("Version 0.7.0 is available");
  expect([...shown(u).querySelectorAll("li")].map((l) => l.textContent)).toEqual(["Faster <maps>", "Works with version 0.6.0 of the mod"]);
  u.ask(false);
  expect([u.asking, updateLine(u.now)]).toEqual([false, "Version 0.7.0 is available"]);
});

test("no message when this is the newest version", async () => {
  const u = make(async () => null);
  await u.check();
  expect([u.asking, updateMessage(u.now), updateLine(u.now)]).toEqual([false, "", "This is the newest version"]);
});

test("a failed check is told only to a player who asked", async () => {
  const u = make(() => Promise.reject("GitHub could not be reached."));
  await u.check(true);
  expect(updateLine(u.now)).toBe("");
  await u.check();
  expect([u.asking, updateLine(u.now)]).toEqual([false, "GitHub could not be reached."]);
});

test("the hourly look finds a later version, and leaves one alone that was put off", async () => {
  const answers = [null, news];
  const call = vi.fn(async () => answers.shift());
  const u = make(call);
  await u.look();
  expect(u.asking).toBe(false);
  await u.look();
  expect(u.asking).toBe(true);
  u.ask(false);
  await u.look();
  expect([u.asking, call.mock.calls.length]).toEqual([false, 2]);
});

test("the download shows how far it is, cannot be put away, and can be tried again", async () => {
  let fail!: (e: string) => void;
  const calls: string[] = [];
  const u = make((name) => {
    calls.push(name);
    return name === "check_update" ? Promise.resolve(news) : new Promise((_, no) => (fail = no));
  });
  await u.check();
  const first = u.install();
  void u.install();
  u.progress(40);
  u.ask(false);
  expect([u.asking, shown(u).querySelector("progress")!.getAttribute("value")]).toEqual([true, "40"]);
  fail("The download is not signed by Vaalytics, so it was not installed.");
  await first;
  expect(shown(u).textContent).toContain("not signed by Vaalytics");
  void u.install();
  expect(calls).toEqual(["check_update", "install_update", "install_update"]);
});
