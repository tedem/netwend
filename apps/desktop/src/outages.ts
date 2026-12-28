// What the outage log says, apart from how the screen draws it.

import type { Outage, OutageCause, OutageLog } from "./types";

export const HOUR = 3_600_000;
/** How many days are drawn; the log holds more. */
export const DAYS = 7;

export interface Stretch {
  from: number;
  to: number;
}

export interface Day {
  /** Midnight to midnight: 23 or 25 hours when the clocks change. */
  from: number;
  to: number;
  /** When the internet was there. */
  up: Stretch[];
  /** When nobody looked. */
  unseen: Stretch[];
  outages: Outage[];
  /** Milliseconds without internet. */
  down: number;
}

export const length = ({ from, to }: Stretch) => Math.max(0, to - from);

const within = <T extends Stretch>(spans: T[], from: number, to: number): T[] =>
  spans.filter((span) => span.to >= from && span.from < to).map((span) => ({ ...span, from: Math.max(span.from, from), to: Math.min(span.to, to) }));

/** What of `whole` none of `parts` covers; they are in order. */
function without(whole: Stretch, parts: Stretch[]): Stretch[] {
  const left: Stretch[] = [];
  let from = whole.from;
  for (const part of parts) {
    if (part.from > from) left.push({ from, to: Math.min(part.from, whole.to) });
    from = Math.max(from, part.to);
  }
  if (from < whole.to) left.push({ from, to: whole.to });
  return left;
}

/** The last days up to `now`, today last. */
export function daysOf(log: OutageLog, now: number): Day[] {
  const today = new Date(now);
  return Array.from({ length: DAYS }, (_, index) => {
    const midnight = (offset: number) => new Date(today.getFullYear(), today.getMonth(), today.getDate() - (DAYS - 1) + index + offset).getTime();
    const day = { from: midnight(0), to: midnight(1) };
    const watched = within(log.watched, day.from, day.to);
    const outages = within(log.outages, day.from, day.to);
    return {
      ...day,
      up: watched.flatMap((span) => without(span, within(outages, span.from, span.to))),
      unseen: without({ from: day.from, to: Math.min(day.to, now) }, watched),
      outages,
      down: outages.reduce((sum, outage) => sum + length(outage), 0),
    };
  });
}

export type DayPart = "night" | "morning" | "afternoon" | "evening";

function partOf(at: number): DayPart {
  const hour = new Date(at).getHours();
  return hour < 6 ? "night" : hour < 12 ? "morning" : hour < 18 ? "afternoon" : "evening";
}

export interface Summary {
  outages: Outage[];
  down: number;
  watched: number;
  longest: number;
  /** Each cause there was, the most frequent first. */
  causes: { cause: OutageCause; count: number; down: number }[];
  /** The cause of more than half of them, when it is known. */
  main: { cause: Exclude<OutageCause, "unknown">; all: boolean; /** When they all came at the same part of the day, and often enough to mean something. */ always: DayPart | null } | null;
}

/** What the days that are drawn come to. */
export function summarizeLog(log: OutageLog, now: number): Summary {
  const from = daysOf(log, now)[0].from;
  const outages = within(log.outages, from, Infinity);
  const causes = [...new Set(outages.map((outage) => outage.cause))]
    .map((cause) => {
      const own = outages.filter((outage) => outage.cause === cause);
      return { cause, count: own.length, down: own.reduce((sum, outage) => sum + length(outage), 0) };
    })
    .sort((a, b) => b.count - a.count || b.down - a.down);
  const first = causes[0];
  let main: Summary["main"] = null;
  if (first && first.cause !== "unknown" && first.count > outages.length / 2) {
    const times = new Set(outages.filter((outage) => outage.cause === first.cause).map((outage) => partOf(outage.from)));
    main = { cause: first.cause, all: first.count === outages.length, always: first.count >= 3 && times.size === 1 ? [...times][0] : null };
  }
  return {
    outages,
    down: outages.reduce((sum, outage) => sum + length(outage), 0),
    watched: within(log.watched, from, now).reduce((sum, span) => sum + length(span), 0),
    longest: Math.max(0, ...outages.map(length)),
    causes,
    main,
  };
}
