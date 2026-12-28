// What the outage log comes to.

import { describe, expect, it } from "vitest";
import { DAYS, daysOf, HOUR, summarizeLog } from "../src/outages";
import type { Outage, OutageLog } from "../src/types";

/** A moment in December 2026, in this computer's time zone. */
const at = (day: number, hour: number, minute = 0) => new Date(2026, 11, day, hour, minute).getTime();
const now = at(29, 16);
const MINUTE = HOUR / 60;

const outage = (day: number, hour: number, minutes: number, cause: Outage["cause"] = "line"): Outage => ({ from: at(day, hour), to: at(day, hour, minutes), cause });
const log = (outages: Outage[], watched = [{ from: at(23, 8), to: now }]): OutageLog => ({ watched, outages, ongoing: false, look: null });

describe("the days", () => {
  it("are the last seven, today last", () => {
    const days = daysOf(log([]), now);
    expect(days).toHaveLength(DAYS);
    expect(days[0].from).toBe(at(23, 0));
    expect(days[6].from).toBe(at(29, 0));
  });

  it("break where the internet did", () => {
    const day = daysOf(log([outage(24, 20, 12)]), now)[1];
    expect(day.up).toEqual([
      { from: at(24, 0), to: at(24, 20) },
      { from: at(24, 20, 12), to: at(25, 0) },
    ]);
    expect(day.down).toBe(12 * MINUTE);
    expect(day.unseen).toEqual([]);
  });

  it("say what wasn't watched, and nothing of what is still to come", () => {
    const days = daysOf(log([], [{ from: at(29, 9), to: at(29, 12) }]), now);
    expect(days[5].unseen).toEqual([{ from: at(28, 0), to: at(29, 0) }]);
    expect(days[6].unseen).toEqual([
      { from: at(29, 0), to: at(29, 9) },
      { from: at(29, 12), to: now },
    ]);
  });

  it("share an outage that goes on past midnight", () => {
    const days = daysOf(log([{ from: at(26, 23, 50), to: at(27, 0, 20), cause: "line" }]), now);
    expect([days[3].down, days[4].down]).toEqual([10 * MINUTE, 20 * MINUTE]);
  });
});

describe("the summary", () => {
  it("names the cause of most outages, and the part of the day they share", () => {
    const summary = summarizeLog(log([outage(24, 20, 12), outage(26, 14, 4, "wifi"), outage(27, 21, 5), outage(28, 20, 2)]), now);
    expect(summary.outages).toHaveLength(4);
    expect(summary.down).toBe(23 * MINUTE);
    expect(summary.longest).toBe(12 * MINUTE);
    expect(summary.causes).toEqual([
      { cause: "line", count: 3, down: 19 * MINUTE },
      { cause: "wifi", count: 1, down: 4 * MINUTE },
    ]);
    expect(summary.main).toEqual({ cause: "line", all: false, always: "evening" });
  });

  it("sees no pattern in two, or at different times", () => {
    expect(summarizeLog(log([outage(27, 21, 5), outage(28, 20, 2)]), now).main).toEqual({ cause: "line", all: true, always: null });
    expect(summarizeLog(log([outage(26, 9, 5), outage(27, 21, 5), outage(28, 20, 2)]), now).main?.always).toBe(null);
  });

  it("blames nobody without a majority or a known cause", () => {
    expect(summarizeLog(log([outage(27, 21, 5), outage(28, 20, 2, "wifi")]), now).main).toBe(null);
    expect(summarizeLog(log([outage(28, 20, 2, "unknown")]), now).main).toBe(null);
  });

  it("counts only the days that are drawn", () => {
    const summary = summarizeLog(log([outage(11, 20, 3)], [{ from: at(11, 8), to: at(11, 23) }, { from: at(29, 9), to: now }]), now);
    expect(summary.outages).toEqual([]);
    expect(summary.watched).toBe(7 * HOUR);
  });
});
