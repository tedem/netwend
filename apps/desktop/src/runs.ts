// The two measurements that run long: the route trace and the load test.
// They live here and not in their screens, so a run goes on, and its result
// stays, while the user looks at something else. One runs at a time: Each
// fills the line or the routers' patience, and two would spoil both.

import { useSyncExternalStore } from "react";
import { errorMessage } from "./api";
import { CANCELED, type Backend, type Hop, type LoadReport, type LoadSample, type RunKind, type TraceReport } from "./types";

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

export interface Runs {
  /** The measurement running now. */
  active: RunKind | null;
  /** Cancel was pressed and the run hasn't ended yet. */
  canceling: boolean;
  trace: TraceRun | null;
  load: LoadRun | null;
}

const EMPTY: Runs = { active: null, canceling: false, trace: null, load: null };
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

export function useRuns(): Runs {
  return useSyncExternalStore(subscribe, () => state);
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

/** Asks the backend to stop the running measurement; its call then resolves with what it has. */
export async function cancelRun(backend: Backend): Promise<void> {
  const kind = state.active;
  if (!kind || state.canceling) return;
  set({ canceling: true });
  try {
    await backend.cancelRun(kind);
  } catch {
    // The run goes on; Cancel can be pressed again.
    if (state.active === kind) set({ canceling: false });
  }
}

/** Whether a finished run was stopped by the user. */
export function wasCanceled(report: { error: string | null } | null): boolean {
  return report?.error === CANCELED;
}

/** Forgets both results, as after Netwend's files were removed. A run in progress goes on. */
export function forgetRuns() {
  set(state.active === "route" ? { load: null } : state.active === "load" ? { trace: null } : { trace: null, load: null });
}
