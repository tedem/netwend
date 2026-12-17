import { useCallback, useEffect, useRef, useState } from "react";
import type { Backend } from "./types";

/** One measurement in a host's series. */
export interface Sample {
  /** Milliseconds since the Unix epoch. */
  at: number;
  /** Connection setup time; null is a lost sample. */
  ms: number | null;
  /** The route Netwend was using, so a change shows on the chart. */
  route: string;
  error: string | null;
}

export interface Target {
  host: string;
  samples: Sample[];
}

export interface SeriesStats {
  sent: number;
  lost: number;
  /** 0 to 100. */
  lossPercent: number;
  last: number | null;
  min: number | null;
  avg: number | null;
  max: number | null;
  /** Mean change between neighbouring answered samples. */
  jitter: number | null;
  p95: number | null;
}

/** Seconds between rounds of probes. */
export const INTERVAL_MS = 1000;
/** Samples kept per host: ten minutes at one a second. */
export const KEEP = 600;
/** Samples the summary numbers cover: the last minute. */
export const WINDOW = 60;

export const defaultHosts = ["tedem.dev", "gateway.discord.gg", "1.1.1.1", "www.google.com"];
const STORAGE_KEY = "netwend.monitor.hosts";

/**
 * Sums up a series. Jitter is the mean absolute difference between
 * consecutive answered samples, the same measure `netwend diagnose latency`
 * prints; a lost sample breaks the chain instead of counting as a jump.
 */
export function summarize(samples: Sample[]): SeriesStats {
  const answered = samples.map((sample) => sample.ms).filter((ms): ms is number => ms !== null);
  const sent = samples.length;
  const lost = sent - answered.length;
  const steps: number[] = [];
  for (let index = 1; index < samples.length; index++) {
    const before = samples[index - 1].ms;
    const after = samples[index].ms;
    if (before !== null && after !== null) steps.push(Math.abs(after - before));
  }
  const sorted = [...answered].sort((a, b) => a - b);
  return {
    sent,
    lost,
    lossPercent: sent ? (lost / sent) * 100 : 0,
    last: samples.length ? samples[samples.length - 1].ms : null,
    min: sorted.length ? sorted[0] : null,
    avg: sorted.length ? sorted.reduce((sum, ms) => sum + ms, 0) / sorted.length : null,
    max: sorted.length ? sorted[sorted.length - 1] : null,
    jitter: steps.length ? steps.reduce((sum, step) => sum + step, 0) / steps.length : null,
    p95: sorted.length ? sorted[Math.min(sorted.length - 1, Math.floor(sorted.length * 0.95))] : null,
  };
}

/** How a series reads to a person, for colour and one word. */
export type Quality = "good" | "fair" | "poor" | "none";

export function quality(stats: SeriesStats): Quality {
  if (stats.sent === 0 || stats.avg === null) return "none";
  if (stats.lossPercent >= 5 || stats.avg > 150 || (stats.jitter ?? 0) > 30) return "poor";
  if (stats.lossPercent > 0 || stats.avg > 80 || (stats.jitter ?? 0) > 10) return "fair";
  return "good";
}

function storedHosts(): string[] {
  try {
    const parsed = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "null");
    if (Array.isArray(parsed) && parsed.every((host) => typeof host === "string") && parsed.length) {
      // discord.com was the first default; tedem.dev took its place.
      const hosts = parsed.map((host: string) => (host === "discord.com" ? "tedem.dev" : host));
      return [...new Set(hosts)];
    }
  } catch {
    // A broken value falls back to the defaults.
  }
  return defaultHosts;
}

/**
 * Probes every host once a second while running. It lives at the top of the
 * app, so measuring continues while the user looks at other screens.
 */
export function useMonitor(backend: Backend | null, route: string) {
  const [targets, setTargets] = useState<Target[]>(() => storedHosts().map((host) => ({ host, samples: [] })));
  const [running, setRunning] = useState(false);
  const [startedAt, setStartedAt] = useState<number | null>(null);
  const busy = useRef(new Set<string>());
  const routeRef = useRef(route);
  routeRef.current = route;
  const hostsRef = useRef(targets.map((target) => target.host));
  hostsRef.current = targets.map((target) => target.host);

  useEffect(() => {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(targets.map((target) => target.host)));
  }, [targets.map((target) => target.host).join("|")]);

  useEffect(() => {
    if (!running || !backend) return;
    const round = () => {
      for (const host of hostsRef.current) {
        // A probe that is still waiting (up to its 2 s timeout) is not doubled.
        if (busy.current.has(host)) continue;
        busy.current.add(host);
        const routeNow = routeRef.current;
        const at = Date.now();
        backend
          .probe(host)
          .then(
            (probe) => ({ at, ms: probe.ms, route: routeNow, error: probe.error }),
            (error: unknown) => ({ at, ms: null, route: routeNow, error: String(error) }),
          )
          .then((sample) => {
            busy.current.delete(host);
            setTargets((current) =>
              current.map((target) =>
                target.host === host ? { ...target, samples: [...target.samples, sample].slice(-KEEP) } : target,
              ),
            );
          });
      }
    };
    round();
    const timer = window.setInterval(round, INTERVAL_MS);
    return () => window.clearInterval(timer);
  }, [running, backend]);

  const start = useCallback(() => {
    setRunning(true);
    setStartedAt((previous) => previous ?? Date.now());
  }, []);
  const pause = useCallback(() => setRunning(false), []);
  const clear = useCallback(() => {
    setTargets((current) => current.map((target) => ({ ...target, samples: [] })));
    setStartedAt((previous) => (previous === null ? null : Date.now()));
  }, []);
  const add = useCallback((host: string) => {
    const clean = host.trim().toLowerCase();
    if (!clean) return;
    setTargets((current) =>
      current.some((target) => target.host === clean) ? current : [...current, { host: clean, samples: [] }],
    );
  }, []);
  const remove = useCallback((host: string) => {
    setTargets((current) => current.filter((target) => target.host !== host));
  }, []);

  return { targets, running, startedAt, start, pause, clear, add, remove };
}

export type Monitor = ReturnType<typeof useMonitor>;
