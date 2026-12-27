import { useSyncExternalStore } from "react";
import { errorMessage } from "./api";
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
  /** Mean change between neighboring answered samples. */
  jitter: number | null;
  p95: number | null;
}

/** Milliseconds between rounds of probes. */
const INTERVAL_MS = 1000;
/** Samples kept per host: 10 minutes at one a second. */
const KEEP = 600;
/** Samples the summary numbers cover: the last minute. */
export const WINDOW = 60;
/** How long answers are gathered before the screen is told, so a round draws once. */
const FLUSH_MS = 200;

const STORAGE_KEY = "netwend.monitor.hosts";

/** The hosts measured and offered until the user chooses their own: large, neutral sites and a bare address. */
export const defaultHosts = ["www.wikipedia.org", "www.cloudflare.com", "1.1.1.1", "github.com"];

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
    // Nearest rank: the smallest value that 95% of the samples don't exceed.
    p95: sorted.length ? sorted[Math.max(0, Math.ceil(sorted.length * 0.95) - 1)] : null,
  };
}

/** How a series reads to a person, for color and one word. */
export type Quality = "good" | "fair" | "poor" | "none";

export function quality(stats: SeriesStats): Quality {
  if (stats.sent === 0 || stats.avg === null) return "none";
  if (stats.lossPercent >= 5 || stats.avg > 150 || (stats.jitter ?? 0) > 30) return "poor";
  if (stats.lossPercent > 0 || stats.avg > 80 || (stats.jitter ?? 0) > 10) return "fair";
  return "good";
}

/** Why a host can't be added; null when it can. */
export type HostProblem = "empty" | "invalid" | "duplicate";

/** A host name or an IP address, as typed: trimmed and in lowercase. */
export function cleanHost(host: string): string {
  return host.trim().toLowerCase();
}

/** Checks a host as the user typed it against the ones already measured. */
export function hostProblem(host: string, existing: string[]): HostProblem | null {
  const clean = cleanHost(host);
  if (!clean) return "empty";
  const name = /^(?=.{1,253}$)([a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?)(\.[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?)*\.?$/;
  const ipv6 = /^[0-9a-f:]*:[0-9a-f:.]*$/;
  if (!name.test(clean) && !ipv6.test(clean)) return "invalid";
  return existing.includes(clean) ? "duplicate" : null;
}

/** The hosts the user chose before; null when they never changed the list. */
function storedHosts(): string[] | null {
  try {
    const parsed: unknown = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "null");
    if (Array.isArray(parsed) && parsed.length && parsed.every((host): host is string => typeof host === "string")) {
      return [...new Set(parsed)];
    }
  } catch {
    // A broken value falls back to the defaults.
  }
  return null;
}

export interface MonitorState {
  targets: Target[];
  running: boolean;
}

/**
 * Probes every host once a second while running. It lives outside the
 * screens, so measuring continues while the user looks at other ones, and
 * only what shows the series is drawn again when samples come in.
 */
class MonitorStore {
  private state: MonitorState;
  private readonly listeners = new Set<() => void>();
  private backend: Backend | null = null;
  private route = "Direct";
  private timer = 0;
  private flushTimer = 0;
  private readonly busy = new Set<string>();
  private pending: { host: string; sample: Sample }[] = [];

  constructor() {
    const stored = typeof localStorage === "undefined" ? null : storedHosts();
    this.state = { targets: (stored ?? defaultHosts).map((host) => ({ host, samples: [] })), running: false };
  }

  subscribe = (listener: () => void): (() => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };

  snapshot = (): MonitorState => this.state;
  isRunning = (): boolean => this.state.running;

  private set(patch: Partial<MonitorState>) {
    this.state = { ...this.state, ...patch };
    this.listeners.forEach((listener) => listener());
  }

  /** Told by the app what to measure with, and how traffic leaves now. */
  attach(backend: Backend | null, route: string) {
    this.backend = backend;
    this.route = route;
  }

  private round = () => {
    const backend = this.backend;
    if (!backend) return;
    for (const { host } of this.state.targets) {
      // A probe that is still waiting (up to its 2 s timeout) isn't doubled.
      if (this.busy.has(host)) continue;
      this.busy.add(host);
      const route = this.route;
      const at = Date.now();
      backend
        .probe(host)
        .then(
          (probe): Sample => ({ at, ms: probe.ms, route, error: probe.error }),
          (error: unknown): Sample => ({ at, ms: null, route, error: errorMessage(error) }),
        )
        .then((sample) => {
          this.busy.delete(host);
          this.pending.push({ host, sample });
          if (!this.flushTimer) this.flushTimer = window.setTimeout(this.flush, FLUSH_MS);
        });
    }
  };

  private flush = () => {
    this.flushTimer = 0;
    const arrived = this.pending;
    this.pending = [];
    if (arrived.length === 0) return;
    this.set({
      targets: this.state.targets.map((target) => {
        const samples = arrived.filter((entry) => entry.host === target.host).map((entry) => entry.sample);
        return samples.length ? { ...target, samples: [...target.samples, ...samples].slice(-KEEP) } : target;
      }),
    });
  };

  start = () => {
    if (this.state.running) return;
    this.set({ running: true });
    this.round();
    this.timer = window.setInterval(this.round, INTERVAL_MS);
  };

  pause = () => {
    window.clearInterval(this.timer);
    this.set({ running: false });
  };

  clear = () => {
    this.pending = [];
    this.set({ targets: this.state.targets.map((target) => ({ ...target, samples: [] })) });
  };

  private persist(targets: Target[]) {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(targets.map((target) => target.host)));
    this.set({ targets });
  }

  /** Adds a host; says why not when it can't. */
  add = (host: string): HostProblem | null => {
    const problem = hostProblem(host, this.state.targets.map((target) => target.host));
    if (problem) return problem;
    this.persist([...this.state.targets, { host: cleanHost(host), samples: [] }]);
    return null;
  };

  remove = (host: string) => {
    this.persist(this.state.targets.filter((target) => target.host !== host));
  };

  /** Back to the default hosts with nothing measured, as after Netwend's files were removed. */
  reset = () => {
    this.pause();
    this.pending = [];
    localStorage.removeItem(STORAGE_KEY);
    this.set({ targets: defaultHosts.map((host) => ({ host, samples: [] })) });
  };
}

export const monitor = new MonitorStore();

/** The series and whether measuring is on; draws again as samples come in. */
export function useMonitor(): MonitorState {
  return useSyncExternalStore(monitor.subscribe, monitor.snapshot);
}

/** Only whether measuring is on, for the sidebar: It doesn't draw again for samples. */
export function useMonitorRunning(): boolean {
  return useSyncExternalStore(monitor.subscribe, monitor.isRunning);
}
