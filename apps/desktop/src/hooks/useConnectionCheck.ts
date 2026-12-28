import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { toast } from "sonner";
import { errorMessage } from "../api";
import { fromBackend, t } from "../i18n";
import type { Backend, ConnectionCheck } from "../types";

// Real requests cost a little, so the connection is checked less often.
const CHECK_MS = 30_000;
// Coming back to the window checks again, unless the last check is this fresh.
const FRESH_MS = 10_000;
// How many checks the charts remember, this session only.
export const HISTORY = 24;

/** One check of a service: when, and how long the answer took; `null` is a failed one. */
export interface Checked {
  at: number;
  ms: number | null;
}

/** The last checks of each service, oldest first. */
export type History = Record<string, Checked[]>;

/**
 * Checks the connection now and then, and on demand. Only the newest check
 * counts: One that was started earlier and ends later is dropped. While the
 * window is hidden the checks go on only with a route on (`watch`), so the
 * tray icon stays right.
 */
export function useConnectionCheck(backend: Backend | null, sites: string[], watch: boolean) {
  const [check, setCheck] = useState<ConnectionCheck | null>(null);
  const [history, setHistory] = useState<History>({});
  const [checking, setChecking] = useState(false);
  const newest = useRef(0);
  const running = useRef(0);
  const live = useRef({ sites, watch, checkedAt: 0 });
  live.current.sites = sites;
  live.current.watch = watch;

  const runCheck = useCallback(async () => {
    if (!backend) return;
    const mine = ++newest.current;
    running.current += 1;
    setChecking(true);
    try {
      const result = await backend.checkConnection(live.current.sites);
      if (mine !== newest.current) return;
      live.current.checkedAt = Date.now();
      setCheck(result);
      setHistory((previous) => {
        const next: History = { ...previous };
        for (const target of result.targets) {
          next[target.name] = [...(previous[target.name] ?? []), { at: result.checkedAt, ms: target.ok ? target.ms : null }].slice(-HISTORY);
        }
        return next;
      });
    } catch (error) {
      if (mine === newest.current) toast.error(t("The connection check didn't run"), { description: fromBackend(errorMessage(error)) });
    } finally {
      running.current -= 1;
      if (running.current === 0) setChecking(false);
    }
  }, [backend]);

  useEffect(() => {
    if (!backend) return;
    void runCheck();
    const timer = window.setInterval(() => {
      if (running.current > 0) return;
      if (document.hidden && !live.current.watch) return;
      void runCheck();
    }, CHECK_MS);
    const onFocus = () => {
      if (running.current === 0 && Date.now() - live.current.checkedAt > FRESH_MS) void runCheck();
    };
    window.addEventListener("focus", onFocus);
    return () => {
      window.clearInterval(timer);
      window.removeEventListener("focus", onFocus);
    };
  }, [backend, runCheck]);

  // The sites have changed, or were read only now: The answers on screen don't cover them.
  const asked = sites.join(" ");
  useEffect(() => {
    if (backend && newest.current > 0) void runCheck();
  }, [asked]);

  // A site that was taken off the list isn't shown, or minded, any more.
  const shown = useMemo(
    () => check && { ...check, targets: check.targets.filter((target) => target.name === "Internet" || asked.split(" ").includes(target.name)) },
    [check, asked],
  );
  return { check: shown, history, checking, runCheck };
}
