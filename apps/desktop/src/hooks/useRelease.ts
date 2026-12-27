import { useCallback, useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import { t } from "../i18n";
import type { Backend, ReleaseInfo } from "../types";

// How often GitHub is asked for a newer release, while the settings say to.
const RELEASE_MS = 6 * 60 * 60 * 1000;

/**
 * What is known about Netwend's releases. GitHub is asked when the app opens
 * and every six hours, only while `enabled`; `checkRelease` asks on demand.
 * A newer release is announced once; the sidebar keeps saying so after that.
 */
export function useRelease(backend: Backend | null, enabled: boolean, onUpdate: () => void) {
  const [release, setRelease] = useState<ReleaseInfo | null>(null);
  const announced = useRef<string | null>(null);
  const update = useRef(onUpdate);
  update.current = onUpdate;

  const checkRelease = useCallback(
    async (announce: boolean) => {
      const found = await backend?.releaseInfo().catch(() => null);
      if (!found) return;
      setRelease(found);
      if (!announce || !found.newer || !found.latest || announced.current === found.latest) return;
      announced.current = found.latest;
      toast.info(t("Netwend v{version} is out", { version: found.latest }), {
        description: t("It can be installed from here, without downloading Netwend again."),
        duration: 30_000,
        action: { label: t("Update"), onClick: () => update.current() },
      });
    },
    [backend],
  );

  useEffect(() => {
    if (!backend || !enabled) return;
    void checkRelease(true);
    const timer = window.setInterval(() => void checkRelease(true), RELEASE_MS);
    return () => window.clearInterval(timer);
  }, [backend, enabled, checkRelease]);

  return { release, checkRelease };
}
