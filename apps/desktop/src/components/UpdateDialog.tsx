import { ExternalLink } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useState } from "react";
import { errorMessage } from "../api";
import { t } from "../i18n";
import type { Backend, ReleaseInfo } from "../types";
import { Button } from "./ui";

/**
 * Asks before replacing Netwend with the latest release, then shows the
 * download. On success the app closes by itself, so only a failure is said.
 */
export function UpdateDialog({
  backend,
  release,
  apps,
  connected,
  onClose,
}: {
  backend: Backend;
  release: ReleaseInfo | null;
  /** Open while not null: the apps open through the running route. */
  apps: string[] | null;
  connected: boolean;
  onClose(): void;
}) {
  const [busy, setBusy] = useState(false);
  const [percent, setPercent] = useState<number | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const open = apps !== null && release?.newer === true;

  useEffect(() => {
    if (!open) return;
    setFailure(null);
    setPercent(null);
    let stop: (() => void) | undefined;
    let gone = false;
    void backend.onUpdateProgress(setPercent).then((unlisten) => (gone ? unlisten() : (stop = unlisten)));
    return () => {
      gone = true;
      stop?.();
    };
  }, [open]);

  useEffect(() => {
    if (!open || busy) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, busy]);

  async function install() {
    setBusy(true);
    setFailure(null);
    setPercent(null);
    try {
      await backend.installUpdate();
    } catch (error) {
      setFailure(errorMessage(error));
    } finally {
      setBusy(false);
    }
  }

  const openPage = () => release?.url && void backend.openRelease(release.url).catch(() => undefined);
  const progress =
    percent === null ? t("Downloading...") : percent < 100 ? t("Downloading... {percent}%", { percent: String(percent) }) : t("Installing...");

  return (
    <AnimatePresence>
      {open && (
        <motion.div
          className="fixed inset-0 z-50 grid place-items-center bg-black/45 p-6 backdrop-blur-[2px]"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          transition={{ duration: 0.15 }}
          onClick={() => !busy && onClose()}
        >
          <motion.div
            role="alertdialog"
            aria-modal="true"
            aria-labelledby="update-title"
            aria-describedby="update-text"
            className="w-full max-w-[400px] rounded-xl bg-bg-2 p-5 shadow-[inset_0_0_0_1px_var(--color-line-2),0_24px_60px_rgb(0_0_0/0.45)]"
            initial={{ opacity: 0, y: 8, scale: 0.98 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: 4, scale: 0.98 }}
            transition={{ duration: 0.18, ease: [0.22, 1, 0.36, 1] }}
            onClick={(event) => event.stopPropagation()}
          >
            <h2 id="update-title" className="text-[15px] font-medium tracking-[-0.01em]">
              {t("Update Netwend to v{version}?", { version: release?.latest ?? "" })}
            </h2>
            <div id="update-text" className="mt-1.5 flex flex-col gap-2 text-[12.5px] leading-relaxed text-fg-2">
              <p>{t("Netwend downloads the new version, closes, and opens again. Your settings and profiles stay.")}</p>
              {connected && <p>{t("The route that is on now is turned off, so connect again afterwards.")}</p>}
              {apps.length > 0 && (
                <p>{t("{apps} closes and opens again without Netwend, so save your work there first.", { apps: apps.join(", ") })}</p>
              )}
            </div>
            {busy && (
              <div className="mt-4" role="status">
                <p className="text-[12.5px] text-fg-2 tabular-nums">{progress}</p>
                <div className="mt-2 h-1 overflow-hidden rounded-full bg-bg-4">
                  <div className="h-full rounded-full bg-accent transition-[width] duration-150" style={{ width: `${percent ?? 0}%` }} />
                </div>
              </div>
            )}
            {failure && (
              <div className="mt-4 text-[12.5px] leading-relaxed" role="alert">
                <p className="text-bad">{t("The update didn't install")}</p>
                <p className="selectable mt-1 font-mono text-[12px] break-words text-fg-2">{failure}</p>
                <p className="mt-1 text-fg-2">{t("You can still download it from its page on GitHub.")}</p>
              </div>
            )}
            <div className="mt-5 flex flex-wrap items-center justify-end gap-2">
              <button
                type="button"
                onClick={openPage}
                className="mr-auto inline-flex items-center gap-1.5 text-[12.5px] text-fg-2 transition-colors hover:text-fg"
              >
                {failure ? t("Open its page") : t("What's new")}
                <ExternalLink className="size-3.5 text-fg-3" aria-hidden />
              </button>
              <Button disabled={busy} onClick={onClose}>
                {t("Later")}
              </Button>
              <Button variant="primary" autoFocus disabled={busy} onClick={() => void install()}>
                {failure ? t("Try again") : t("Update and reopen")}
              </Button>
            </div>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
}
