import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { Particles, startMotion } from "./motion";
import { THEMES } from "./themes";

let frames: FrameRequestCallback[];
let scene: HTMLElement;
beforeEach(() => {
  frames = [];
  vi.stubGlobal("requestAnimationFrame", (f: FrameRequestCallback) => frames.push(f));
  vi.stubGlobal("cancelAnimationFrame", (id: number) => (frames[id - 1] = () => {}));
  scene = document.createElement("div");
  scene.innerHTML = `<div class="art"></div><div class="heart"></div><canvas></canvas>`;
});
afterEach(() => vi.unstubAllGlobals());

const run = (n: number, from = 0) => {
  for (let i = 1; i <= n; i++) for (const f of frames.splice(0)) f(from + i * 16);
};

test("no frames while stopped", () => {
  const motion = startMotion(scene);
  motion.setRunning(true);
  run(5);
  expect(frames.length).toBe(1);
  motion.setRunning(false);
  run(3);
  expect(frames.length).toBe(0);
  motion.loot(500);
  expect(frames.length).toBe(0);
  motion.setRunning(true);
  motion.setRunning(true);
  expect(frames.length).toBe(1);
});

test("particles never exceed 200", () => {
  const p = new Particles();
  for (let i = 0; i < 50; i++) p.burst(70, 100, 100);
  expect(p.all.length).toBe(200);
  for (let i = 0; i < 500; i++) {
    p.step(0.05, { x: 100, y: 100, look: THEMES.red, size: 600, bottom: 400 });
    expect(p.all.length).toBeLessThanOrEqual(200);
  }
});

test("embers come on their own, sparks burn out", () => {
  const p = new Particles();
  p.burst(14, 0, 0);
  expect(p.all.length).toBe(14);
  for (let i = 0; i < 60; i++) p.step(0.05, { x: 0, y: 0, look: THEMES.stars, size: 600, bottom: 400 });
  expect(p.all.length).toBeGreaterThan(0);
  expect(p.all.every((x) => !x.spark)).toBe(true);
});
