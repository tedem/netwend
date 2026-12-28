// What Checkup makes of its measurements: where a connection is slow, and
// what it is good enough for. Apart from how the screen draws it.

import type { LoadReport } from "./types";

/** The answers from one stop on the way, in milliseconds. */
export interface Reach {
  samples: number[];
  sent: number;
}

/** What was measured. A stop that didn't answer, or wasn't asked yet, is null. */
export interface Readings {
  /** What this computer connects with, such as "Wi-Fi"; null without a network. */
  kind: string | null;
  /** A VPN or WARP carries the traffic, so the provider's part can't be seen. */
  tunneled: boolean;
  /** macOS keeps Netwend off the local network. */
  kept: boolean;
  router: Reach | null;
  provider: Reach | null;
  internet: Reach | null;
  /** How long names take to look up, and how long at the fastest public resolver. */
  dns: { ms: number | null; best: number | null } | null;
  load: LoadReport | null;
  /** The user's sites that don't answer while the internet does. */
  silent: string[];
}

export const NOTHING: Readings = { kind: null, tunneled: false, kept: false, router: null, provider: null, internet: null, dns: null, load: null, silent: [] };

/** A stretch of the way: to the router, on to the provider, and out to the internet. */
export type Stretch = "home" | "line" | "beyond";

export type Finding = "offline" | "no-internet" | Stretch | "tunnel" | "unclear" | "dns" | "busy" | "narrow" | "site" | "fine";

export function median(samples: number[]): number | null {
  if (samples.length === 0) return null;
  const sorted = [...samples].sort((a, b) => a - b);
  const middle = sorted.length / 2;
  return sorted.length % 2 ? sorted[Math.floor(middle)] : (sorted[middle - 1] + sorted[middle]) / 2;
}

const typical = (reach: Reach | null) => (reach ? median(reach.samples) : null);

/** The share of requests without an answer; too few of them say nothing. */
const loss = (reach: Reach | null) => (reach && reach.sent >= 5 ? 1 - reach.samples.length / reach.sent : 0);

/** The mean change from one answer to the next. */
export function jitter(samples: number[]): number {
  if (samples.length < 2) return 0;
  return samples.slice(1).reduce((sum, sample, index) => sum + Math.abs(sample - samples[index]), 0) / (samples.length - 1);
}

const LOSS = 0.2;

/** A Wi-Fi that sleeps between packets answers late now and then, so a single late answer isn't trouble. */
function troubleAtHome(router: Reach): boolean {
  const late = router.samples.filter((sample) => sample > 80).length;
  return (typical(router) ?? 0) > 25 || loss(router) >= LOSS || (router.sent >= 5 && late / router.sent >= 0.3);
}

/** The first thing on the way that explains a slow connection: What is nearest slows everything after it. */
export function finding(readings: Readings): Finding {
  const { router, provider, internet, dns, load, silent } = readings;
  if (readings.kind === null) return "offline";
  if (!internet) return "no-internet";
  if (router && troubleAtHome(router)) return "home";

  const out = typical(internet) ?? 0;
  const near = typical(router) ?? 0;
  const at = typical(provider);
  // A router of the provider may answer late and still pass traffic on quickly: What lies behind it has to be late too.
  const line = at !== null && at - near > 50 && out - near > 40;
  const slow = loss(internet) >= LOSS || line || out - near > 120;
  if (slow) {
    if (readings.tunneled) return "tunnel";
    if (!router) return "unclear";
    return !line && at !== null && loss(internet) < LOSS ? "beyond" : "line";
  }
  if (dns && (dns.ms === null ? dns.best !== null : dns.ms > 120 && dns.best !== null && dns.ms > dns.best * 3)) return "dns";
  if (load?.addedMs != null && load.addedMs >= 100) return "busy";
  if (load?.download.mbps != null && load.download.mbps < 10) return "narrow";
  if (silent.length > 0) return "site";
  return "fine";
}

/** The stretch to blame for a finding, where there is one. */
export function stretchOf(found: Finding): Stretch | null {
  return found === "home" || found === "line" || found === "beyond" ? found : found === "no-internet" ? "line" : null;
}

export type Grade = "good" | "fair" | "poor";
export type Activity = "calls" | "games" | "films" | "browsing";

const grade = (poor: boolean, fair: boolean): Grade => (poor ? "poor" : fair ? "fair" : "good");

/** What the connection is good enough for; null when too little was measured to say. */
export function activities(readings: Readings): Record<Activity, Grade> | null {
  const { internet, load } = readings;
  const delay = typical(internet);
  if (!internet || delay === null || !load || load.error) return null;
  const uneven = jitter(internet.samples);
  const lost = loss(internet);
  const added = load.addedMs ?? 0;
  const down = load.download.mbps ?? Infinity;
  const up = load.upload.mbps ?? Infinity;
  return {
    calls: grade(lost >= LOSS || delay > 300 || down < 1 || up < 1, lost > 0 || delay > 150 || uneven > 30 || added >= 150 || up < 2),
    games: grade(lost >= LOSS || delay > 150 || uneven > 50, lost > 0 || delay > 70 || uneven > 20 || added >= 60),
    films: grade(down < 5, down < 15),
    browsing: grade(delay > 400 || down < 2, delay > 200 || down < 8 || finding(readings) === "dns"),
  };
}

/** From here on, an answer over a stretch is slow, and from there bad, in milliseconds. */
const LIMITS: Record<Stretch, [slow: number, bad: number]> = { home: [20, 60], line: [50, 110], beyond: [60, 160] };

export interface Part {
  stretch: Stretch;
  /** What the stretch adds by itself; null while it isn't known. */
  ms: number | null;
  /** Each answer: how high it stands, from 0 to 1, and how good it is. */
  beats: { height: number; grade: Grade }[];
}

/** The way cut into its stretches, each with only the delay it adds to what was measured before it. */
export function parts(readings: Readings): Part[] {
  const part = (stretch: Stretch, to: Reach | null, before: number): Part => {
    const until = typical(to);
    if (!to || until === null) return { stretch, ms: null, beats: [] };
    const [slow, bad] = LIMITS[stretch];
    const beats = to.samples.map((sample) => {
      const added = Math.max(0, sample - before);
      return { height: Math.tanh(added / bad), grade: grade(added > bad, added > slow) };
    });
    return { stretch, ms: Math.max(0, until - before), beats };
  };
  const home = typical(readings.router);
  const line = typical(readings.provider);
  return [part("home", readings.router, 0), part("line", readings.provider, home ?? 0), part("beyond", readings.internet, line ?? home ?? 0)];
}
