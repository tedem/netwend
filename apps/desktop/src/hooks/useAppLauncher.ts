import { useCallback, useRef, useState } from "react";
import { toast } from "sonner";
import { errorMessage } from "../api";
import { list } from "../format";
import { fromBackend, plural, t } from "../i18n";
import type { Backend, Launched } from "../types";

const failed = (title: string, error: unknown) => toast.error(title, { description: fromBackend(errorMessage(error)) });

/** A chosen app that is open, but not through Netwend. */
export interface Elsewhere {
  name: string;
  executable: string;
}

/**
 * Opening a chosen app through its route, and restarting the ones a stopped route left behind.
 * `inPlace` says that the screen in front shows `elsewhere` itself.
 */
export function useAppLauncher(backend: Backend | null, inPlace: boolean) {
  const [elsewhere, setElsewhere] = useState<Elsewhere | null>(null);
  const shown = useRef(inPlace);
  shown.current = inPlace;
  const forget = useCallback(() => setElsewhere(null), []);

  /**
   * Opens one app and says how it went. An app open without the route is
   * offered a restart, which `restart` does. Opened by Netwend `itself`, one
   * that is already on the route needs no word. Resolves with how it went.
   */
  const openApp = useCallback(
    async (executable: string, { restart = false, itself = false } = {}): Promise<Launched | null> => {
      if (!backend) return null;
      try {
        const app = await backend.launchApp(executable, restart);
        const name = app.name;
        setElsewhere(app.outcome === "open-elsewhere" ? { name, executable } : null);
        switch (app.outcome) {
          case "opened":
            toast.success(t("{name} opened", { name }));
            break;
          case "restarted":
            toast.success(t("{name} restarted through Netwend", { name }));
            break;
          case "already-routed":
            if (!itself) toast.success(t("{name} is already open through Netwend", { name }));
            break;
          case "open-elsewhere":
            if (shown.current) break;
            toast.warning(t("{name} is open without Netwend", { name }), {
              description: t("Restart it so its connections go through Netwend."),
              duration: 20_000,
              action: { label: t("Restart"), onClick: () => void openApp(executable, { restart: true }) },
            });
            break;
          case "missing":
            toast.warning(t("{name} is no longer where it was", { name }));
            break;
          default:
            toast.error(t("{name} didn't open", { name }), { description: fromBackend(app.message) });
        }
        return app;
      } catch (error) {
        failed(t("The app didn't open"), error);
        return null;
      }
    },
    [backend],
  );

  const restartLeftBehind = useCallback(async () => {
    if (!backend) return;
    try {
      for (const app of await backend.restartAppsLeftBehind()) {
        const name = app.name;
        if (app.outcome === "restarted-directly") toast.success(t("{name} restarted without Netwend", { name }));
        else if (app.ok) toast.success(t("{name} restarted through Netwend", { name }));
        else toast.error(t("{name} didn't restart", { name }), { description: fromBackend(app.message) });
      }
    } catch (error) {
      failed(t("That didn't work"), error);
    }
  }, [backend]);

  /**
   * Apps opened through a route that has stopped still point at it, and
   * can't connect: says so, and offers to restart them. `but` is one whose
   * restart is already offered. Resolves with whether there was something to say.
   */
  const offerRestart = useCallback(async (but?: string): Promise<boolean> => {
    if (!backend) return false;
    const names = (await backend.appsLeftBehind().catch(() => [])).filter((name) => name !== but);
    if (names.length === 0) return false;
    toast.warning(t("{apps} can't connect until restarted", { apps: list(names) }), {
      description: plural(names.length, "The route it was opened through is off.", "The route they were opened through is off."),
      duration: 20_000,
      action: { label: t("Restart"), onClick: () => void restartLeftBehind() },
    });
    return true;
  }, [backend, restartLeftBehind]);

  return { openApp, offerRestart, elsewhere, forget };
}
