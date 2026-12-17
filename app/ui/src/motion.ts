// Embers, stars and sparks around the heart of the painting. Nothing here runs while the window is not looked at.
import { $ } from "./dom";

const MOST = 200;
const RICH = 100; // Chaos Orbs

interface Particle {
  x: number;
  y: number;
  vx: number;
  vy: number;
  size: number;
  age: number;
  life: number;
  phase: number;
  spark: boolean;
}

interface Place {
  x: number;
  y: number;
  stars: boolean;
  /** The size of the glow around the heart: everything is spread in measure of it. */
  size: number;
  /** Where the painting ends. */
  bottom: number;
}

export class Particles {
  all: Particle[] = [];
  private time = 0;

  burst(count: number, x: number, y: number): void {
    for (let i = 0; i < count; i++) {
      const angle = Math.random() * 2 * Math.PI;
      const speed = 60 + Math.random() * 260;
      const [cos, sin] = [Math.cos(angle), Math.sin(angle)];
      this.all.push({
        x: x + cos * 40, y: y + sin * 40, vx: cos * speed, vy: sin * speed * 0.8 - 40,
        size: 0.8 + Math.random() * 1.8, age: 0, life: 0.7 + Math.random() * 1.1, phase: 0, spark: true,
      });
    }
    this.all.splice(0, this.all.length - MOST);
  }

  step(dt: number, at: Place): void {
    this.time += dt;
    const own = this.all.filter((p) => !p.spark).length;
    if (own < (at.stars ? 60 : 75) && this.all.length < MOST && Math.random() < dt * 22) this.all.push(drifting(at));
    this.all = this.all.filter((p) => (p.age += dt) < p.life);
    for (const p of this.all) {
      if (p.spark) {
        p.vx *= 1 - 1.6 * dt;
        p.vy = p.vy * (1 - 1.6 * dt) + 30 * dt;
      } else if (!at.stars) p.vx += Math.sin(this.time / 0.7 + p.phase) * 9 * dt;
      p.x += p.vx * dt;
      p.y += p.vy * dt;
    }
  }

  draw(g: CanvasRenderingContext2D, at: Place): void {
    const dot = (p: Particle, radius: number, colour: string, alpha: number) => {
      g.globalAlpha = alpha;
      g.fillStyle = colour;
      g.beginPath();
      g.arc(p.x, p.y, radius, 0, 7);
      g.fill();
    };
    for (const p of this.all) {
      const part = p.age / p.life;
      const glow = Math.sin(Math.PI * (p.spark ? 0.5 + part / 2 : part));
      const twinkle = at.stars && !p.spark ? 0.55 + 0.45 * Math.sin(this.time / 0.26 + p.phase) : 0.9;
      // Clear of the numbers on the left and of the panel below.
      const left = within((p.x - at.x) / (at.size * 0.4) + 2);
      const below = within((at.bottom - p.y) / 90);
      const alpha = glow * twinkle * left * below;
      if (alpha <= 0) continue;
      dot(p, p.size * 4, at.stars ? "#8fc4ff" : "#ff5a1e", alpha * 0.28);
      dot(p, p.size, at.stars ? "#eaf4ff" : "#ffd08a", alpha);
    }
  }
}

const within = (x: number) => Math.max(0, Math.min(1, x));

function drifting({ x, y, stars, size, bottom }: Place): Particle {
  const random = (from: number, span: number) => from + Math.random() * span;
  return {
    x: x + random(-0.75, 1.5) * size,
    y: stars ? random(0, bottom) : y + random(0, 0.4) * size,
    vx: stars ? random(3, 5) : random(-9, 18),
    vy: stars ? random(-3, 2) : random(-48, 34),
    size: random(0.5, 1.5),
    age: 0,
    life: stars ? random(5, 6) : random(3, 4),
    phase: random(0, 6),
    spark: false,
  };
}

export interface Motion {
  setRunning(on: boolean): void;
  loot(chaos: number | null): void;
}

export function startMotion(scene: HTMLElement): Motion {
  const canvas = $<HTMLCanvasElement>("canvas", scene);
  const heart = $(".heart", scene);
  const art = $(".art", scene);
  const g = canvas.getContext("2d");
  const particles = new Particles();
  let frame = 0;
  let last = 0;

  const place = (): Place => ({
    x: heart.offsetLeft + heart.offsetWidth / 2,
    y: heart.offsetTop + heart.offsetHeight / 2,
    stars: document.documentElement.classList.contains("stars"),
    size: heart.offsetWidth,
    bottom: art.offsetTop + art.offsetHeight,
  });

  const tick = (now: number) => {
    frame = requestAnimationFrame(tick);
    const at = place();
    particles.step(Math.min(0.05, Math.max(0, now - last) / 1000), at);
    last = now;
    if (!g) return;
    const box = canvas.getBoundingClientRect();
    const [w, h] = [Math.round(box.width * devicePixelRatio), Math.round(box.height * devicePixelRatio)];
    if (canvas.width !== w || canvas.height !== h) [canvas.width, canvas.height] = [w, h];
    const scale = w / (scene.clientWidth || w);
    g.setTransform(1, 0, 0, 1, 0, 0);
    g.clearRect(0, 0, w, h);
    g.setTransform(scale, 0, 0, scale, 0, 0);
    particles.draw(g, at);
  };

  return {
    setRunning(on) {
      document.documentElement.classList.toggle("still", !on);
      if (on && !frame) {
        last = performance.now();
        frame = requestAnimationFrame(tick);
      } else if (!on && frame) {
        cancelAnimationFrame(frame);
        frame = 0;
      }
    },
    loot(chaos) {
      if (!frame) return;
      const at = place();
      particles.burst((chaos ?? 0) >= RICH ? 70 : 14, at.x, at.y);
      const gem = document.querySelector<HTMLElement>("#gem");
      gem?.classList.remove("hit");
      void gem?.offsetWidth; // starts the flare again
      gem?.classList.add("hit");
    },
  };
}

/** The painting leans a little away from the cursor. */
export function followCursor(shell: HTMLElement, scene: HTMLElement): void {
  shell.addEventListener("pointermove", (e) => {
    if (document.documentElement.classList.contains("still")) return;
    const box = shell.getBoundingClientRect();
    scene.style.setProperty("--px", `${((0.5 - (e.clientX - box.left) / box.width) * 18).toFixed(1)}px`);
    scene.style.setProperty("--py", `${((0.5 - (e.clientY - box.top) / box.height) * 12).toFixed(1)}px`);
  });
}
