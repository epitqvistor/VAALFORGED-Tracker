import { expect, test } from "vitest";
import type { Theme } from "./api";
import { look, THEMES, wear } from "./themes";

test("one look at a time, with its own pictures", () => {
  const html = document.documentElement;
  html.className = "still";
  for (const theme of Object.keys(THEMES) as Theme[]) {
    wear(theme);
    expect([...html.classList].sort()).toEqual(["still", theme].sort());
    expect(html.style.getPropertyValue("--painting")).toBe(`url(http://art.localhost/painting/${theme})`);
    expect(html.style.getPropertyValue("--rail")).toBe(`url(http://art.localhost/ui/${theme}/top)`);
    expect(look()).toBe(THEMES[theme]);
  }
});
