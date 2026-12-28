import clsx from "clsx";
import { animate, motion, useMotionTemplate, useMotionValue, useReducedMotion, useSpring, useTransform, type MotionValue } from "motion/react";
import { useEffect, useRef, type MouseEvent, type PointerEvent, type ReactNode } from "react";
import { EASE } from "../../motion";
import type { Pulse } from "../../pulse";
import { Line } from "./Line";

/** How far the button leans toward the pointer, in degrees, and how far its sign moves, in pixels. */
const LEAN = 9;
const DRIFT = 4;
/** The power sign: a ring open at the top right by a quarter, from this angle on. */
const REST = -45;
const OPEN = 0.75;
/** How long the check mark stays. */
const HOLD_MS = 850;

/** What the sign is made of; each part is drawn from 0 to 1. */
interface Sign {
  ring: MotionValue<number>;
  turn: MotionValue<number>;
  stem: MotionValue<number>;
  check: MotionValue<number>;
}

/**
 * The one button of the window, between this computer's own connection and
 * Netwend's. Its sign tells what happens: The ring closes in on itself and
 * turns while Netwend connects, closes around a check mark once it has, and
 * opens again to the power sign. The color comes from the sign outward and
 * goes back to where it was pressed.
 */
export function PowerButton({
  on,
  works,
  busy,
  pulse,
  far,
  route,
  disabled,
  label,
  onPress,
}: {
  on: boolean;
  /** Whether the connection that is on carries traffic. */
  works: boolean;
  busy: boolean;
  pulse: Pulse;
  /** Netwend's way is long on purpose, as through Tor. */
  far: boolean;
  /** What stands under Netwend's line. */
  route: ReactNode;
  disabled: boolean;
  label: string;
  onPress(): void;
}) {
  const still = useReducedMotion() ?? false;
  const sign: Sign = { ring: useMotionValue(OPEN), turn: useMotionValue(REST), stem: useMotionValue(1), check: useMotionValue(0) };
  const flood = useMotionValue(on ? 1 : 0);
  const sway = useMotionValue(0);
  const size = useMotionValue(1);
  // Where the color comes from and goes to, in percent of the button.
  const fromX = useMotionValue(50);
  const fromY = useMotionValue(50);
  const reach = useTransform(flood, [0, 1], [0, 102]);
  const colored = useMotionTemplate`circle(${reach}% at ${fromX}% ${fromY}%)`;

  // Where the pointer is, from -1 to 1 both ways.
  const spring = { stiffness: 220, damping: 18, mass: 0.6 };
  const x = useSpring(0, spring);
  const y = useSpring(0, spring);
  const leanX = useTransform(y, [-1, 1], [LEAN, -LEAN]);
  const leanY = useTransform(x, [-1, 1], [-LEAN, LEAN]);
  const driftX = useTransform(x, [-1, 1], [-DRIFT, DRIFT]);
  const driftY = useTransform(y, [-1, 1], [-DRIFT, DRIFT]);
  const lightX = useTransform(x, [-1, 1], [0, 100]);
  const lightY = useTransform(y, [-1, 1], [0, 100]);
  const light = useMotionTemplate`radial-gradient(circle at ${lightX}% ${lightY}%, rgb(255 255 255 / 0.22), transparent 62%)`;

  const phase = busy ? "busy" : on ? "on" : "off";
  const last = useRef(phase);
  /** Whether what goes on now should end with a connection. */
  const connecting = useRef(false);

  useEffect(() => {
    const before = last.current;
    last.current = phase;
    if (before === phase && phase !== "busy") return;
    const { ring, turn, stem, check } = sign;
    if (still) {
      // The same signs, without the way between them.
      ring.jump(phase === "busy" ? 0.4 : OPEN);
      turn.jump(REST);
      stem.jump(phase === "busy" ? 0 : 1);
      check.jump(0);
      flood.jump(phase === "on" ? 1 : 0);
      return;
    }
    const going: { stop(): void }[] = [];
    let over = false;
    const go = (value: MotionValue<number>, to: number | number[], options: object) => {
      const movement = animate(value, to as number, options);
      going.push(movement);
      return movement;
    };
    /** The ring stops where it opens at the top right, never turning back. */
    const settle = () => go(turn, Math.ceil((turn.get() + 90 - REST) / 360) * 360 + REST, { duration: 0.7, ease: EASE });

    const play = async () => {
      if (phase === "busy") {
        if (before !== "busy") connecting.current = before === "off";
        go(check, 0, { duration: 0.12 });
        go(stem, 0, { duration: 0.26, ease: "easeIn" });
        go(flood, 0, { duration: 0.6, ease: EASE });
        go(turn, turn.get() + 360, { duration: 1.05, ease: "linear", repeat: Infinity });
        await go(ring, 0.16, { duration: 0.4, ease: "easeInOut" });
        if (!over) go(ring, 0.6, { duration: 0.8, ease: "easeInOut", repeat: Infinity, repeatType: "mirror" });
        return;
      }
      settle();
      if (phase === "on") {
        fromX.set(50);
        fromY.set(50);
        go(flood, 1, { duration: 0.85, ease: EASE });
        go(size, [1, 1.06, 1], { duration: 0.7, times: [0, 0.35, 1], ease: "easeOut" });
        if (works) {
          go(stem, 0, { duration: 0.1 });
          await go(ring, 1, { duration: 0.42, ease: "easeInOut" });
          if (over) return;
          await go(check, 1, { duration: 0.34, ease: "easeOut" });
          await new Promise((done) => window.setTimeout(done, HOLD_MS));
          if (over) return;
          await go(check, 0, { duration: 0.2, ease: "easeIn" });
          if (over) return;
        }
      } else {
        go(flood, 0, { duration: 0.6, ease: EASE });
        go(check, 0, { duration: 0.12 });
        // It shakes its head: Connecting didn't work.
        if (before === "busy" && connecting.current) go(sway, [0, -9, 8, -5, 3, 0], { duration: 0.45, ease: "easeInOut" });
      }
      go(ring, OPEN, { duration: 0.45, ease: EASE });
      go(stem, 1, { type: "spring", stiffness: 380, damping: 24 });
    };
    void play();
    return () => {
      over = true;
      going.forEach((movement) => movement.stop());
    };
    // The rest are motion values, which never change.
  }, [phase, still]);

  const level = () => {
    x.set(0);
    y.set(0);
  };
  const follow = (event: PointerEvent<HTMLDivElement>) => {
    if (still || disabled || event.pointerType === "touch") return;
    const box = event.currentTarget.getBoundingClientRect();
    const within = (part: number) => Math.max(-1, Math.min(1, part * 2 - 1));
    x.set(within((event.clientX - box.left) / box.width));
    y.set(within((event.clientY - box.top) / box.height));
  };
  const press = (event: MouseEvent<HTMLButtonElement>) => {
    const box = event.currentTarget.getBoundingClientRect();
    // A key press has no place: It counts as the middle.
    const keyed = event.detail === 0;
    fromX.set(keyed ? 50 : ((event.clientX - box.left) / box.width) * 100);
    fromY.set(keyed ? 50 : ((event.clientY - box.top) / box.height) * 100);
    onPress();
  };

  return (
    <div className="relative flex shrink-0 justify-center">
      <Line pulse={pulse} far={far} route={route} />
      <div className="relative" onPointerMove={follow} onPointerLeave={level}>
        <motion.button
          type="button"
          aria-label={label}
          aria-busy={busy}
          disabled={disabled || busy}
          onClick={press}
          whileTap={still ? undefined : { scale: 0.93 }}
          transition={{ type: "spring", stiffness: 520, damping: 20 }}
          style={{ x: sway, rotateX: leanX, rotateY: leanY, transformPerspective: 620 }}
          className={clsx(
            "relative block size-36 rounded-full bg-rest text-fg transition-shadow duration-300 focus-visible:outline-offset-[6px] short:size-[120px]",
            "shadow-[0_0_0_1px_var(--color-line),0_1px_2px_rgb(0_0_0/0.06),0_8px_24px_rgb(0_0_0/0.06)] hover:shadow-[0_0_0_1px_var(--color-line-2),0_1px_2px_rgb(0_0_0/0.08),0_8px_24px_rgb(0_0_0/0.1)]",
            disabled && !busy && "opacity-50",
          )}
        >
          <motion.span aria-hidden style={{ scale: size }} className="absolute inset-0 block">
            <Glyph sign={sign} x={driftX} y={driftY} className={busy ? "text-accent" : undefined} />
            {/* The same once more, white on the color, seen only as far as the color has come. */}
            <motion.span style={{ clipPath: colored }} className="lit absolute -inset-px block overflow-hidden rounded-full text-white">
              <motion.span style={{ background: light }} className="absolute inset-0" />
              <Glyph sign={sign} x={driftX} y={driftY} />
            </motion.span>
          </motion.span>
        </motion.button>
      </div>
    </div>
  );
}

/** The sign in the middle: a ring, and in it the stem of the power sign or a check mark. */
function Glyph({ sign, x, y, className }: { sign: Sign; x: MotionValue<number>; y: MotionValue<number>; className?: string }) {
  // Drawn as one dash with a gap longer than the path. A round end would
  // leave a dot where nothing is drawn.
  const dash = (drawn: number) => `${drawn} 3`;
  const seen = (drawn: number) => (drawn < 0.02 ? 0 : 1);
  const ring = useTransform(sign.ring, dash);
  const stem = useTransform(sign.stem, dash);
  const check = useTransform(sign.check, dash);
  const stemSeen = useTransform(sign.stem, seen);
  const checkSeen = useTransform(sign.check, seen);
  return (
    <motion.span style={{ x, y }} className={clsx("absolute inset-0 grid place-items-center transition-colors duration-300", className)}>
      <svg viewBox="0 0 24 24" className="size-[52px]" fill="none" stroke="currentColor" strokeWidth={1.6} strokeLinecap="round" strokeLinejoin="round">
        <motion.g style={{ rotate: sign.turn, transformBox: "view-box", transformOrigin: "12px 12.5px" }}>
          <motion.circle cx={12} cy={12.5} r={9} pathLength={1} style={{ strokeDasharray: ring }} />
        </motion.g>
        <motion.path d="M12 11.5V2.5" pathLength={1} style={{ strokeDasharray: stem, opacity: stemSeen }} />
        <motion.path d="M8 12.9l2.8 2.8 5.3-5.8" pathLength={1} style={{ strokeDasharray: check, opacity: checkSeen }} />
      </svg>
    </motion.span>
  );
}
