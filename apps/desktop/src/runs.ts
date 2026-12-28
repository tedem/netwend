// The measurements that run long: the route trace, the load test, and
// Checkup, which uses both.
// They live here and not in their screens, so a run goes on, and its result
// stays, while the user looks at something else. One runs at a time: Each
// fills the line or the routers' patience, and two would spoil both.

import { useSyncExternalStore } from "react";
import { errorMessage } from "./api";
import { NOTHING, type Reach, type Readings } from "./checkup";
import { CANCELED, type Backend, type Hop, type LoadReport, type LoadSample, type PingReport, type RunKind, type TraceReport } from "./types";

export interface TraceRun {
  host: string;
  /** How this computer's traffic left when the trace began. */
  route: string;
  hops: Hop[];
  report: TraceReport | null;
  /** The trace couldn't run at all. */
  failure: string | null;
  /** Milliseconds since the Unix epoch, when it began. */
  at: number;
}

export interface LoadRun {
  route: string;
  samples: LoadSample[];
  report: LoadReport | null;
  failure: string | null;
  at: number;
}

export interface CheckupRun {
  readings: Readings;
  /** What it looks at now, or null once it has ended. */
  step: 1 | 2 | 3 | 4 | null;
  canceled: boolean;
  failure: string | null;
  at: number;
}

export interface Runs {
  /** The measurement running now. */
  active: RunKind | "checkup" | null;
  /** Cancel was pressed and the run hasn't ended yet. */
  canceling: boolean;
  trace: TraceRun | null;
  load: LoadRun | null;
  checkup: CheckupRun | null;
}

const EMPTY: Runs = { active: null, canceling: false, trace: null, load: null, checkup: null };
let state: Runs = EMPTY;
const listeners = new Set<() => void>();

function set(patch: Partial<Runs>) {
  state = { ...state, ...patch };
  listeners.forEach((listener) => listener());
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** The runs as they are now, outside of rendering. */
export const currentRuns = (): Runs => state;

export function useRuns(): Runs {
  return useSyncExternalStore(subscribe, currentRuns);
}

/** Traces the route to `host`, unless a measurement is already running. */
export async function startTrace(backend: Backend, host: string, route: string): Promise<void> {
  if (state.active) return;
  const run: TraceRun = { host, route, hops: [], report: null, failure: null, at: Date.now() };
  set({ active: "route", canceling: false, trace: run });
  const update = (patch: Partial<TraceRun>) => state.trace?.at === run.at && set({ trace: { ...state.trace, ...patch } });
  try {
    const report = await backend.traceRoute(host, (hop) => update({ hops: [...(state.trace?.hops ?? []), hop] }));
    update({ report, hops: report.hops });
  } catch (error) {
    update({ failure: errorMessage(error) });
  } finally {
    set({ active: null, canceling: false });
  }
}

/** Runs the load test, unless a measurement is already running. */
export async function startLoad(backend: Backend, route: string): Promise<void> {
  if (state.active) return;
  const run: LoadRun = { route, samples: [], report: null, failure: null, at: Date.now() };
  set({ active: "load", canceling: false, load: run });
  const update = (patch: Partial<LoadRun>) => state.load?.at === run.at && set({ load: { ...state.load, ...patch } });
  try {
    const report = await backend.loadTest((sample) => update({ samples: [...(state.load?.samples ?? []), sample] }));
    update({ report });
  } catch (error) {
    update({ failure: errorMessage(error) });
  } finally {
    set({ active: null, canceling: false });
  }
}

const reach = (report: PingReport): Reach | null => (report.samplesMs.length ? { samples: report.samplesMs, sent: report.sent } : null);

/** An address of a home network: a second router there, not the provider's. */
const atHome = (address: string) => address.startsWith("192.168.");

/** The provider is one of the first routers after the user's own; further out, it is someone else. */
const PROVIDER_WITHIN = 5;

/**
 * Looks at each part of the way to the internet in turn, and at `sites`, to
 * find what makes the connection slow. All of it goes out directly, except
 * the requests to the sites, which take the way Netwend connects.
 */
export async function startCheckup(backend: Backend, sites: string[]): Promise<void> {
  if (state.active) return;
  const run: CheckupRun = { readings: NOTHING, step: 1, canceled: false, failure: null, at: Date.now() };
  set({ active: "checkup", canceling: false, checkup: run });
  const update = (patch: Partial<CheckupRun>) => state.checkup?.at === run.at && set({ checkup: { ...state.checkup, ...patch } });
  const read = (patch: Partial<Readings>) => state.checkup && update({ readings: { ...state.checkup.readings, ...patch } });
  const stopped = () => state.canceling;
  try {
    const { network } = await backend.networkInfo();
    const { gateway } = network;
    if (stopped() || !network.interface) return;
    const tunneled = network.internetVia !== network.interface.name && network.tunnels.some((tunnel) => tunnel.name === network.internetVia);
    read({ kind: network.interface.kind, tunneled });
    const router = gateway ? await backend.ping(gateway) : null;
    read({ router: router && reach(router), kept: router?.error?.startsWith("No route to host") ?? false });

    if (stopped()) return;
    update({ step: 2 });
    // In a tunnel, the routers on the way aren't the provider's.
    if (!tunneled) {
      let provider: Hop | undefined;
      let ending = false;
      await backend.traceRoute("1.1.1.1", (hop) => {
        const samples = hop.samplesMs.filter((sample) => sample !== null);
        // The router answers here even where macOS keeps Netwend from asking it.
        if (hop.address === gateway && samples.length && !state.checkup?.readings.router) read({ router: { samples, sent: hop.samplesMs.length } });
        if (!provider && hop.ttl > 1 && hop.ttl <= PROVIDER_WITHIN && hop.address && hop.address !== gateway && hop.address !== "1.1.1.1" && !atHome(hop.address)) provider = hop;
        if (!ending && (provider || hop.ttl >= PROVIDER_WITHIN)) {
          ending = true;
          void backend.cancelRun("route").catch(() => undefined);
        }
      });
      if (stopped()) return;
      if (provider?.address) {
        const samples = provider.samplesMs.filter((sample) => sample !== null);
        read({ provider: reach(await backend.ping(provider.address)) ?? (samples.length ? { samples, sent: provider.samplesMs.length } : null) });
      }
    }

    if (stopped()) return;
    update({ step: 3 });
    const [internet, resolvers, check] = await Promise.all([backend.ping("1.1.1.1"), backend.compareResolvers(), backend.checkConnection(sites)]);
    let far = reach(internet);
    if (!far) {
      // Some networks drop ping and carry everything else.
      const { samplesMs, sent } = await backend.testLatency("1.1.1.1");
      const samples = samplesMs.filter((sample) => sample !== null);
      far = samples.length ? { samples, sent } : null;
    }
    const system = resolvers.find((resolver) => resolver.system);
    const best = resolvers.flatMap((resolver) => (resolver.system || resolver.medianMs === null ? [] : [resolver.medianMs]));
    const online = check.targets.some((target) => target.name === "Internet" && target.ok);
    read({
      internet: far,
      dns: system ? { ms: system.medianMs, best: best.length ? Math.min(...best) : null } : null,
      silent: online ? check.targets.filter((target) => !target.ok).map((target) => target.name) : [],
    });

    if (stopped() || !far) return;
    update({ step: 4 });
    read({ load: await backend.loadTest(() => undefined) });
  } catch (error) {
    update({ failure: errorMessage(error) });
  } finally {
    update({ step: null, canceled: stopped() });
    set({ active: null, canceling: false });
  }
}

/** Asks the backend to stop the running measurement; its call then resolves with what it has. */
export async function cancelRun(backend: Backend): Promise<void> {
  const kind = state.active;
  if (!kind || state.canceling) return;
  set({ canceling: true });
  try {
    // Checkup may be in either, and ends by itself between them.
    await Promise.all((kind === "checkup" ? (["route", "load"] as const) : [kind]).map((run) => backend.cancelRun(run)));
  } catch {
    // The run goes on; Cancel can be pressed again.
    if (state.active === kind) set({ canceling: false });
  }
}

/** Whether a finished run was stopped by the user. */
export function wasCanceled(report: { error: string | null } | null): boolean {
  return report?.error === CANCELED;
}

/** Forgets the results, as after Netwend's files were removed. A run in progress goes on. */
export function forgetRuns() {
  const { active, trace, load, checkup } = state;
  set({ trace: active === "route" ? trace : null, load: active === "load" ? load : null, checkup: active === "checkup" ? checkup : null });
}
