// Results that outlive the screen that asked for them. Screens are taken
// down when the user moves to another one; what they measured stays here
// until Netwend closes, and an answer that arrives meanwhile is still kept.

import { useCallback, useSyncExternalStore } from "react";

const values = new Map<string, unknown>();
const listeners = new Map<string, Set<() => void>>();

function subscribe(key: string, listener: () => void): () => void {
  let set = listeners.get(key);
  if (!set) listeners.set(key, (set = new Set()));
  set.add(listener);
  return () => set.delete(listener);
}

function write(key: string, value: unknown) {
  values.set(key, value);
  listeners.get(key)?.forEach((listener) => listener());
}

/** Like `useState`, kept under `key` while the app is open. */
export function useKept<T>(key: string, initial: T): [T, (next: T | ((previous: T) => T)) => void] {
  if (!values.has(key)) values.set(key, initial);
  const value = useSyncExternalStore(
    useCallback((listener: () => void) => subscribe(key, listener), [key]),
    () => values.get(key) as T,
  );
  const set = useCallback(
    (next: T | ((previous: T) => T)) => {
      const previous = values.get(key) as T;
      write(key, typeof next === "function" ? (next as (previous: T) => T)(previous) : next);
    },
    [key],
  );
  return [value, set];
}

/** Keeps `value` under `key` from outside the screen that uses it, as when another screen opens it on something. */
export const keep: (key: string, value: unknown) => void = write;

/** Forgets everything kept, as after Netwend's files were removed. */
export function forgetKept() {
  const keys = [...values.keys()];
  values.clear();
  for (const key of keys) listeners.get(key)?.forEach((listener) => listener());
}
