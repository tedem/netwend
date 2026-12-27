import { useCallback } from "react";
import { toast } from "sonner";
import { errorMessage } from "../api";
import { list } from "../format";
import { fromBackend, plural, t } from "../i18n";
import type { Backend } from "../types";

const failed = (title: string, error: unknown) => toast.error(title, { description: fromBackend(errorMessage(error)) });

/** Opening the chosen apps through their route, and restarting the ones a stopped route left behind. */
export function useAppLauncher(backend: Backend | null) {
  /**
   * Opens the running apps and says how each went. An app open
   * without the route is offered a restart, which `restart` does.
   */
  const openApps = useCallback(
    async (restart = false) => {
      if (!backend) return;
      try {
        for (const app of await backend.launchApps(restart)) {
          const name = app.name;
          switch (app.outcome) {
            case "opened":
              toast.success(t("{name} opened", { name }));
              break;
            case "restarted":
              toast.success(t("{name} restarted through Netwend", { name }));
              break;
            case "already-routed":
              toast.success(t("{name} is already open through Netwend", { name }));
              break;
            case "open-elsewhere":
              toast.warning(t("{name} is open without Netwend", { name }), {
                description: t("Restart it so its connections go through Netwend."),
                duration: 20_000,
                action: { label: t("Restart"), onClick: () => void openApps(true) },
              });
              break;
            case "missing":
              toast.warning(t("{name} is no longer where it was", { name }));
              break;
            default:
              toast.error(t("{name} didn't open", { name }), { description: fromBackend(app.message) });
          }
        }
      } catch (error) {
        failed(t("The apps didn't open"), error);
      }
    },
    [backend],
  );

  const restartDirectly = useCallback(async () => {
    if (!backend) return;
    try {
      for (const app of await backend.restartAppsDirectly()) {
        if (app.ok) toast.success(t("{name} restarted without Netwend", { name: app.name }));
        else toast.error(t("{name} didn't restart", { name: app.name }), { description: fromBackend(app.message) });
      }
    } catch (error) {
      failed(t("That didn't work"), error);
    }
  }, [backend]);

  /**
   * Apps opened through a route that has stopped still point at it, and
   * can't connect: says so, and offers to restart them without it.
   */
  const offerDirectRestart = useCallback(async () => {
    if (!backend) return;
    const names = await backend.appsLeftBehind().catch(() => []);
    if (names.length === 0) return;
    toast.warning(t("{apps} can't connect until restarted", { apps: list(names) }), {
      description: plural(names.length, "The route it was opened through is off.", "The route they were opened through is off."),
      duration: 20_000,
      action: { label: t("Restart"), onClick: () => void restartDirectly() },
    });
  }, [backend, restartDirectly]);

  return { openApps, offerDirectRestart };
}
