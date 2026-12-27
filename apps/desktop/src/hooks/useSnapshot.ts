import { useCallback, useEffect, useRef, useState } from "react";
import { errorMessage, loadBackend } from "../api";
import type { Backend, Snapshot } from "../types";

// The CLI can change the engine behind the window's back, so keep checking.
const REFRESH_MS = 4000;
// With the window hidden nobody watches; the tray icon is all that follows.
const HIDDEN_REFRESH_MS = 30_000;

/**
 * The backend and its latest snapshot, read again every few seconds, less
 * often while the window is hidden, and at once when it comes back.
 */
export function useSnapshot() {
  const [backend, setBackend] = useState<Backend | null>(null);
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  /** Why the latest read failed; an older snapshot may still be shown. */
  const [loadError, setLoadError] = useState<string | null>(null);
  const loading = useRef<Promise<Backend> | null>(null);

  const refresh = useCallback(async () => {
    try {
      loading.current ??= loadBackend();
      const api = await loading.current;
      setBackend(api);
      setSnapshot(await api.snapshot());
      setLoadError(null);
    } catch (error) {
      setLoadError(errorMessage(error));
    }
  }, []);

  useEffect(() => {
    let timer = 0;
    const again = () => {
      window.clearTimeout(timer);
      timer = window.setTimeout(() => void refresh().finally(again), document.hidden ? HIDDEN_REFRESH_MS : REFRESH_MS);
    };
    const now = () => {
      if (document.hidden) return again();
      void refresh().finally(again);
    };
    void refresh().finally(again);
    document.addEventListener("visibilitychange", now);
    window.addEventListener("focus", now);
    return () => {
      window.clearTimeout(timer);
      document.removeEventListener("visibilitychange", now);
      window.removeEventListener("focus", now);
    };
  }, [refresh]);

  return { backend, snapshot, setSnapshot, loadError, refresh };
}
