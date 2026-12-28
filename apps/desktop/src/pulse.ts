import { useEffect, useState } from "react";
import type { Checked } from "./hooks/useConnectionCheck";
import type { Backend } from "./types";

/** Milliseconds between two measurements. */
export const BEAT_MS = 1000;
/** Enough to reach the edge of a wide window. */
const KEEP = 48;
/** After a pause this long, what came before says nothing about now. */
const STALE_MS = 5000;

/** How one measurement reads: well, slower than it should be, or bad. */
export type Beat = "good" | "slow" | "bad";

/** The middle of the answers; null without any. */
export function typical(beats: Checked[]): number | null {
  const answered = beats.flatMap((beat) => (beat.ms === null ? [] : [beat.ms])).sort((a, b) => a - b);
  return answered.length ? answered[Math.floor(answered.length / 2)] : null;
}

/**
 * A time is judged against the `usual` one, as a steady 90 ms is only the way
 * to a server far off. By itself, it counts once people notice it, except on
 * a way that is `far` on purpose, as through Tor: There only twice the usual
 * time is slow, and four times is bad.
 */
export function judge(ms: number | null, usual: number, far = false): Beat {
  if (far) return ms === null || ms > usual * 4 ? "bad" : ms > usual * 2 ? "slow" : "good";
  if (ms === null || ms > 300 || ms - usual > 100) return "bad";
  return ms > 150 || ms - usual > 30 ? "slow" : "good";
}

/** How far a time stands from the usual one, from -1 (much shorter) to 1 (much longer, or no answer). */
export function swing(ms: number | null, usual: number): number {
  return ms === null ? 1 : Math.tanh((ms - usual) / Math.max(15, usual * 0.5));
}

/** The measurements of both ways, oldest first. */
export interface Pulse {
  /** Directly from this computer, whether Netwend connects anything or not. */
  own: Checked[];
  /** The way Netwend connects, since it does. */
  netwend: Checked[];
}

/** They outlive the screen that shows them, so another tab in between loses nothing. */
let kept: Pulse & { route: string | null } = { own: [], netwend: [], route: null };

/** `beats` with one more at the end, or that one alone when the others are from another time. */
export function add(beats: Checked[], beat: Checked): Checked[] {
  const last = beats[beats.length - 1];
  return [...(last && beat.at - last.at > STALE_MS ? [] : beats), beat].slice(-KEEP);
}

/**
 * Measures both ways once a second. `route` is what Netwend connects with,
 * null for nothing, and while it is only `changing`, its times don't count.
 * All of it rests while the window is hidden.
 */
export function usePulse(backend: Backend, route: string | null, changing: boolean): Pulse {
  const [pulse, setPulse] = useState<Pulse>(kept);
  useEffect(() => {
    const show = (next: Partial<typeof kept>) => {
      kept = { ...kept, ...next };
      setPulse(kept);
    };
    if (route !== kept.route) show({ route, netwend: [] });
    let over = false;
    let waiting = false;
    const beat = async () => {
      if (waiting || document.hidden) return;
      waiting = true;
      const beats = await backend.pulse().catch(() => null);
      waiting = false;
      if (over || !beats) return;
      const at = Date.now();
      show({
        ...(beats.own && { own: add(kept.own, { at, ms: beats.own.ms }) }),
        ...(beats.netwend && route !== null && !changing && { netwend: add(kept.netwend, { at, ms: beats.netwend.ms }) }),
      });
    };
    void beat();
    const timer = window.setInterval(() => void beat(), BEAT_MS);
    return () => {
      over = true;
      window.clearInterval(timer);
    };
  }, [backend, route, changing]);
  return pulse;
}
