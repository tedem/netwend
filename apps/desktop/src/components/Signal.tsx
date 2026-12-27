import { useEffect, useRef } from "react";
import type { Phase } from "../status";
import { darkPalette as palette } from "../palette";

/**
 * The living signal: a fiber-optic cable. It comes in from the right in a dark
 * jacket, ends in a metal ferrule, and its glass strands fan out to the left,
 * each at its own depth: Far strands are soft and dim, near ones sharp, with a
 * glint along the glass. Light runs inside the strands and blooms at their
 * tips. The light follows the connection.
 *
 *  connected   a steady stream of pulses, tips bright
 *  connecting  pulses leave the ferrule together, in waves
 *  idle        tips glow faintly, now and then a slow pulse
 *  error       light dies part-way with a red flare; tips go dark
 *  checking    a band of light sweeps out along every strand
 *
 * Drawn on a canvas with additive light, about 30 times a second. Nothing is
 * drawn while the window is hidden or another window is in front, and with
 * reduced motion it draws one still frame per state.
 */

type Rgb = [number, number, number];

interface Look {
  /** Pulses started per strand per second. */
  rate: number;
  speed: number;
  /** 0 to 1: pulses leave together. */
  wave: number;
  /** 0 to 1: light dies part-way. */
  cut: number;
  /** How bright the tips glow at rest. */
  glow: number;
  color: Rgb;
}

const mix = (a: number, b: number, k: number) => a + (b - a) * k;
const rgb = (hex: string): Rgb => [
  parseInt(hex.slice(1, 3), 16),
  parseInt(hex.slice(3, 5), 16),
  parseInt(hex.slice(5, 7), 16),
];
const mixRgb = (a: Rgb, b: Rgb, k: number): Rgb => [mix(a[0], b[0], k), mix(a[1], b[1], k), mix(a[2], b[2], k)];
const css = (c: Rgb, alpha: number) => `rgba(${c[0] | 0},${c[1] | 0},${c[2] | 0},${Math.max(0, Math.min(1, alpha))})`;
const clamp01 = (x: number) => Math.max(0, Math.min(1, x));

const looks: Record<Phase, Look> = {
  connected: { rate: 0.32, speed: 1, wave: 0, cut: 0, glow: 1, color: mixRgb(rgb(palette.ok), rgb(palette.tide), 0.5) },
  connecting: { rate: 0.3, speed: 1.5, wave: 1, cut: 0, glow: 0.75, color: rgb(palette.warn) },
  idle: { rate: 0.05, speed: 0.6, wave: 0, cut: 0, glow: 0.55, color: rgb(palette.accent) },
  error: { rate: 0.18, speed: 0.8, wave: 0, cut: 1, glow: 0.18, color: rgb(palette.accent) },
  checking: { rate: 0.1, speed: 0.8, wave: 0, cut: 0, glow: 0.7, color: rgb(palette.accent) },
};

const GLASS = rgb("#9fb3dc");
const SHEEN = rgb("#e6edff");
const CORE = rgb("#fbfcff");
const RED = rgb(palette.bad);
const SCAN = rgb(palette.accent);
const STRANDS = 44;
const STEPS = 44;
const BOKEH = 14;
const SCAN_SECONDS = 2.2;
const TAIL = 0.14;
/** The least time between two frames: about 30 a second. */
const FRAME_MS = 1000 / 30 - 2;

/** A fixed pseudo-random number in [0, 1) for each seed. */
const hash = (n: number) => {
  const x = Math.sin(n * 127.1 + 311.7) * 43758.5453;
  return x - Math.floor(x);
};

interface Strand {
  /** 0 far, 1 near. */
  z: number;
  /** Where it leaves the ferrule, -1 to 1 across its face. */
  lane: number;
  /** Its tip, as shares of the field. */
  tipX: number;
  tipY: number;
  /** How far it sags or lifts between ferrule and tip. */
  bow: number;
  sway: number;
  /** For an error: where light dies along it. */
  breakAt: number;
}

interface Pulse {
  strand: number;
  at: number;
  speed: number;
}

/** Strands sorted far to near, so near ones are drawn over far ones. */
const strands: Strand[] = Array.from({ length: STRANDS }, (_, i) => {
  const z = hash(i + 0.5) ** 0.8;
  const spread = hash(i + 20.1) * 2 - 1;
  const reach = 0.16 + 0.46 * hash(i + 41.3);
  return {
    z,
    lane: hash(i + 63.7) * 2 - 1,
    tipX: 0.86 - reach * (0.75 + 0.25 * z),
    tipY: 0.52 + spread * (0.16 + 0.55 * reach),
    bow: (hash(i + 85.9) - 0.5) * 0.25,
    sway: 0.4 + 0.6 * hash(i + 12.3),
    breakAt: 0.35 + 0.35 * hash(i + 99.1),
  };
}).sort((a, b) => a.z - b.z);

const bokeh = Array.from({ length: BOKEH }, (_, i) => ({
  x: 0.12 + 0.75 * hash(i + 200.5),
  y: 0.1 + 0.8 * hash(i + 300.5),
  r: 6 + 12 * hash(i + 400.5),
  a: 0.025 + 0.05 * hash(i + 500.5),
}));

export function Signal({ phase, scanning, className }: { phase: Phase; scanning: boolean; className?: string }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const target = useRef({ phase, scanning });
  target.current = { phase, scanning };
  /** Draws again when the state changes while nothing is moving. */
  const restart = useRef<() => void>(() => undefined);
  useEffect(() => restart.current(), [phase, scanning]);

  useEffect(() => {
    const element = canvas.current;
    const context = element?.getContext("2d");
    if (!element || !context) return;

    const still = window.matchMedia("(prefers-reduced-motion: reduce)");
    const first = looks[target.current.phase];
    const look: Look = { ...first, color: [...first.color] };
    const flash = new Float32Array(STRANDS);
    const paths = strands.map(() => new Float32Array((STEPS + 1) * 2));
    let pulses: Pulse[] = [];
    let scan = target.current.scanning ? 1 : 0;
    let scanClock = 0;
    let waveClock = 0;
    let time = 0;
    let last = performance.now();
    let frame = 0;
    let width = 0;
    let height = 0;

    const resize = () => {
      const ratio = Math.min(window.devicePixelRatio || 1, 2);
      const box = element.getBoundingClientRect();
      width = box.width;
      height = box.height;
      element.width = Math.round(width * ratio);
      element.height = Math.round(height * ratio);
      context.setTransform(ratio, 0, 0, ratio, 0, 0);
    };

    /** The ferrule: where the strands leave the cable. */
    const ferrule = () => ({ x: width * 0.86, y: height * 0.52, r: Math.min(9, height * 0.06) });

    /** Samples every strand as a cubic curve from the ferrule to its tip. */
    const layout = () => {
      const f = ferrule();
      strands.forEach((strand, index) => {
        const sway = Math.sin(time * 0.5 + index * 1.3) * 3 * strand.sway * (0.5 + strand.z);
        const x0 = f.x;
        const y0 = f.y + strand.lane * f.r * 0.7;
        const x3 = strand.tipX * width;
        const y3 = strand.tipY * height + sway;
        // Leaves the ferrule straight, then bends out toward its tip.
        const x1 = x0 - (x0 - x3) * 0.35;
        const y1 = y0;
        const x2 = x3 + (x0 - x3) * 0.3;
        const y2 = y3 + strand.bow * height;
        const path = paths[index];
        for (let s = 0; s <= STEPS; s++) {
          const t = s / STEPS;
          const m = 1 - t;
          path[s * 2] = m * m * m * x0 + 3 * m * m * t * x1 + 3 * m * t * t * x2 + t * t * t * x3;
          path[s * 2 + 1] = m * m * m * y0 + 3 * m * m * t * y1 + 3 * m * t * t * y2 + t * t * t * y3;
        }
      });
    };

    const at = (index: number, t: number): [number, number] => {
      const path = paths[index];
      const f = clamp01(t) * STEPS;
      const s = Math.min(STEPS - 1, Math.floor(f));
      const k = f - s;
      return [mix(path[s * 2], path[s * 2 + 2], k), mix(path[s * 2 + 1], path[s * 2 + 3], k)];
    };

    const trace = (index: number, from = 0, to = 1) => {
      const path = paths[index];
      const a = Math.floor(from * STEPS);
      const b = Math.ceil(to * STEPS);
      context.beginPath();
      context.moveTo(path[a * 2], path[a * 2 + 1]);
      for (let s = a + 1; s <= b; s++) context.lineTo(path[s * 2], path[s * 2 + 1]);
    };

    const spawn = (strand: number, start = 0) =>
      pulses.push({ strand, at: start, speed: (0.3 + 0.2 * hash(strand * 3.1 + time)) * (0.9 + 0.2 * Math.random()) });

    const draw = () => {
      context.clearRect(0, 0, width, height);
      context.lineCap = "round";
      context.lineJoin = "round";
      layout();
      const f = ferrule();
      const scanAt = (scanClock % SCAN_SECONDS) / SCAN_SECONDS;

      // Out-of-focus light far behind the strands.
      context.globalCompositeOperation = "lighter";
      for (const spot of bokeh) {
        const x = spot.x * width;
        const y = spot.y * height + Math.sin(time * 0.2 + spot.r) * 2;
        const glow = context.createRadialGradient(x, y, 0, x, y, spot.r);
        glow.addColorStop(0, css(look.color, spot.a * (0.4 + 0.6 * look.glow)));
        glow.addColorStop(0.7, css(look.color, spot.a * 0.5 * (0.4 + 0.6 * look.glow)));
        glow.addColorStop(1, css(look.color, 0));
        context.fillStyle = glow;
        context.fillRect(x - spot.r, y - spot.r, spot.r * 2, spot.r * 2);
      }
      context.globalCompositeOperation = "source-over";

      // The glass: a body, light scattered from inside towards the tip, and a
      // glint along the top edge. Far strands are wider and fainter, as if out
      // of focus.
      strands.forEach((strand, index) => {
        const z = strand.z;
        const [tx, ty] = at(index, 1);
        const blur = 1 - z;
        trace(index);
        context.strokeStyle = css(GLASS, (0.05 + 0.12 * z) * (1 - 0.4 * blur));
        context.lineWidth = 0.6 + 1.1 * z + 1.6 * blur;
        context.stroke();

        const scatter = context.createLinearGradient(f.x, f.y, tx, ty);
        const leak = (0.05 + 0.2 * z) * look.glow;
        scatter.addColorStop(0, css(look.color, 0));
        scatter.addColorStop(0.6, css(look.color, leak * 0.25));
        scatter.addColorStop(1, css(look.color, leak));
        if (scan > 0.01) {
          const band = css(SCAN, Math.min(1, (0.25 + 0.5 * z) * scan));
          scatter.addColorStop(clamp01(scanAt - 0.06), css(look.color, leak * 0.3));
          scatter.addColorStop(clamp01(scanAt), band);
          scatter.addColorStop(clamp01(scanAt + 0.06), css(look.color, leak * 0.4));
        }
        context.strokeStyle = scatter;
        context.lineWidth = 0.4 + 0.5 * z;
        context.stroke();

        if (z > 0.45) {
          context.save();
          context.translate(0, -0.45 * (0.5 + z));
          trace(index, 0.08, 1);
          context.strokeStyle = css(SHEEN, 0.05 + 0.13 * (z - 0.45));
          context.lineWidth = 0.35;
          context.stroke();
          context.restore();
        }
      });

      context.globalCompositeOperation = "lighter";

      // Pulses inside the strands: a hot core in a colored bloom.
      for (const pulse of pulses) {
        const strand = strands[pulse.strand];
        const z = strand.z;
        const dying = look.cut > 0.01 && pulse.at > strand.breakAt;
        const fade = dying ? clamp01(1 - (pulse.at - strand.breakAt) * 25) : 1;
        const head = Math.min(pulse.at, 1);
        const tail = Math.max(0, head - TAIL);
        const color = dying ? RED : look.color;
        const segments = 10;
        let previous = at(pulse.strand, tail);
        for (let s = 1; s <= segments; s++) {
          const k = s / segments;
          const next = at(pulse.strand, tail + (head - tail) * k);
          const strength = k * k * fade * (0.5 + 0.5 * z) * clamp01(pulse.at * 8);
          context.beginPath();
          context.moveTo(previous[0], previous[1]);
          context.lineTo(next[0], next[1]);
          context.strokeStyle = css(color, 0.16 * strength);
          context.lineWidth = 4 + 3 * z;
          context.stroke();
          context.strokeStyle = css(mixRgb(color, CORE, 0.65 * k), 0.95 * strength);
          context.lineWidth = 0.7 + 0.6 * z;
          context.stroke();
          previous = next;
        }
        if (dying && pulse.at - strand.breakAt < 0.05) {
          const [x, y] = at(pulse.strand, strand.breakAt);
          const r = 6 + 6 * z;
          const glow = context.createRadialGradient(x, y, 0, x, y, r);
          glow.addColorStop(0, css(RED, 0.7 * fade));
          glow.addColorStop(1, css(RED, 0));
          context.fillStyle = glow;
          context.fillRect(x - r, y - r, r * 2, r * 2);
        }
      }

      // Tips: the light leaving each strand, with a soft bloom.
      strands.forEach((strand, index) => {
        const z = strand.z;
        const [x, y] = at(index, 1);
        const twinkle = 0.85 + 0.15 * Math.sin(time * (1.3 + z) + index * 2.1);
        const lit = (0.18 + 0.55 * z) * look.glow * twinkle + flash[index];
        if (lit < 0.01) return;
        const bloom = (5 + 9 * z) * (1 + 0.8 * Math.min(1, flash[index]));
        const glow = context.createRadialGradient(x, y, 0, x, y, bloom);
        glow.addColorStop(0, css(look.color, Math.min(1, 0.5 * lit)));
        glow.addColorStop(0.3, css(look.color, Math.min(1, 0.18 * lit)));
        glow.addColorStop(1, css(look.color, 0));
        context.fillStyle = glow;
        context.fillRect(x - bloom, y - bloom, bloom * 2, bloom * 2);
        context.beginPath();
        context.arc(x, y, 0.6 + 0.9 * z, 0, Math.PI * 2);
        context.fillStyle = css(mixRgb(look.color, CORE, 0.75), Math.min(1, lit * 1.2));
        context.fill();
      });

      context.globalCompositeOperation = "source-over";

      // The cable's jacket running off to the right, and its metal ferrule.
      const jacket = context.createLinearGradient(0, f.y - f.r * 1.5, 0, f.y + f.r * 1.5);
      jacket.addColorStop(0, "#1d2638");
      jacket.addColorStop(0.3, "#2a3550");
      jacket.addColorStop(0.55, "#131a28");
      jacket.addColorStop(1, "#080b12");
      context.fillStyle = jacket;
      const jx = f.x + 7;
      context.beginPath();
      context.roundRect(jx, f.y - f.r * 1.25, width - jx + 4, f.r * 2.5, f.r * 0.6);
      context.fill();
      const metal = context.createLinearGradient(0, f.y - f.r, 0, f.y + f.r);
      metal.addColorStop(0, "#5d6a86");
      metal.addColorStop(0.28, "#c9d3ea");
      metal.addColorStop(0.5, "#6f7c99");
      metal.addColorStop(1, "#2a3246");
      context.fillStyle = metal;
      context.beginPath();
      context.roundRect(f.x - 2, f.y - f.r, 11, f.r * 2, 2);
      context.fill();
      // The ferrule's face, lit faintly by the light going in.
      const face = context.createRadialGradient(f.x - 2, f.y, 0, f.x - 2, f.y, f.r * 2.2);
      face.addColorStop(0, css(look.color, 0.35 * look.glow));
      face.addColorStop(1, css(look.color, 0));
      context.globalCompositeOperation = "lighter";
      context.fillStyle = face;
      context.fillRect(f.x - 2 - f.r * 2.2, f.y - f.r * 2.2, f.r * 4.4, f.r * 4.4);
      context.globalCompositeOperation = "source-over";
    };

    const advance = (dt: number) => {
      const goal = looks[target.current.phase];
      const k = 1 - Math.exp(-dt * 2.4);
      look.rate = mix(look.rate, goal.rate, k);
      look.speed = mix(look.speed, goal.speed, k);
      look.wave = mix(look.wave, goal.wave, k);
      look.cut = mix(look.cut, goal.cut, k);
      look.glow = mix(look.glow, goal.glow, k);
      look.color = mixRgb(look.color, goal.color, k);
      scan = mix(scan, target.current.scanning ? 1 : 0, 1 - Math.exp(-dt * 5));
      scanClock = scan > 0.01 ? scanClock + dt : 0;
      time += dt;

      waveClock += dt;
      if (look.wave > 0.5) {
        if (waveClock > 0.9 / look.speed) {
          waveClock = 0;
          for (let i = 0; i < STRANDS; i++) if (Math.random() < 0.5) spawn(i);
        }
      } else {
        for (let i = 0; i < STRANDS; i++) if (Math.random() < look.rate * dt) spawn(i);
      }

      for (const pulse of pulses) {
        const before = pulse.at;
        pulse.at += pulse.speed * look.speed * dt;
        if (before < 1 && pulse.at >= 1 && look.cut < 0.5) {
          flash[pulse.strand] = Math.min(1.6, flash[pulse.strand] + 1.1);
        }
      }
      pulses = pulses.filter(
        (pulse) => pulse.at < 1 + TAIL && !(look.cut > 0.01 && pulse.at > strands[pulse.strand].breakAt + 0.06),
      );
      for (let i = 0; i < STRANDS; i++) flash[i] *= Math.exp(-dt * 3);
    };

    const step = (now: number) => {
      frame = requestAnimationFrame(step);
      if (now - last < FRAME_MS) return;
      const dt = Math.min(0.05, (now - last) / 1000);
      last = now;
      advance(dt);
      draw();
    };

    let moving = false;
    const start = () => {
      cancelAnimationFrame(frame);
      moving = false;
      if (document.hidden) return;
      if (still.matches || !document.hasFocus()) {
        // A still frame: settle the look and place a few pulses on the strands.
        const goal = looks[target.current.phase];
        Object.assign(look, goal, { color: [...goal.color] });
        pulses = [];
        for (let i = 0; i < STRANDS; i += 4) spawn(i, 0.3 + 0.5 * hash(i + 7));
        time = 1.5;
        scan = 0;
        draw();
        return;
      }
      moving = true;
      last = performance.now();
      frame = requestAnimationFrame(step);
    };
    restart.current = () => {
      if (!moving) start();
    };

    resize();
    // Begin mid-flow rather than with dark strands.
    for (let i = 0; i < 60; i++) advance(0.05);
    start();
    const observer = new ResizeObserver(() => {
      resize();
      if (still.matches) draw();
    });
    observer.observe(element);
    document.addEventListener("visibilitychange", start);
    still.addEventListener("change", start);
    window.addEventListener("focus", start);
    window.addEventListener("blur", start);

    return () => {
      restart.current = () => undefined;
      window.removeEventListener("focus", start);
      window.removeEventListener("blur", start);
      cancelAnimationFrame(frame);
      observer.disconnect();
      document.removeEventListener("visibilitychange", start);
      still.removeEventListener("change", start);
    };
  }, []);

  return <canvas ref={canvas} className={className} aria-hidden />;
}
