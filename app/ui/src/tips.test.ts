import { expect, test } from "vitest";
import { startTips } from "./tips";

test("a tooltip goes with what it was about, and follows its words", () => {
  document.body.innerHTML = `<main><p data-tip="5 c">x</p><div id="tip" hidden></div></main>`;
  const [tip, p] = [document.querySelector<HTMLElement>("#tip")!, document.querySelector("p")!];
  const settle = startTips(document.querySelector("main")!);
  p.dispatchEvent(new MouseEvent("pointermove", { bubbles: true }));
  expect([tip.hidden, tip.textContent]).toEqual([false, "5 c"]);
  p.dataset.tip = "6 c";
  settle();
  expect(tip.textContent).toBe("6 c");
  p.remove();
  settle();
  expect(tip.hidden).toBe(true);
});
