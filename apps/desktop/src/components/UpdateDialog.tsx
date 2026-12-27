import { ExternalLink } from "lucide-react";
import { useEffect, useState } from "react";
import { errorMessage } from "../api";
import { list, percent as percentText } from "../format";
import { fromBackend, plural, t } from "../i18n";
import type { Backend, ReleaseInfo } from "../types";
import { Dialog, DialogButtons } from "./Dialog";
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
    void backend.onUpdateProgress(setPercent).then(
      (unlisten) => (gone ? unlisten() : (stop = unlisten)),
      () => undefined,
    );
    return () => {
      gone = true;
      stop?.();
    };
  }, [open, backend]);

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
    percent === null ? t("Downloading...") : percent < 100 ? t("Downloading... {percent}", { percent: percentText(percent) }) : t("Installing...");

  return (
    <Dialog
      alert
      open={open}
      busy={busy}
      onClose={onClose}
      title={t("Update Netwend to v{version}?", { version: release?.latest ?? "" })}
      description={
        <>
          <p>{t("Netwend downloads the new version, closes, and opens again. Your settings and chosen apps stay.")}</p>
          {connected && <p>{t("The route that is on now is turned off, so connect again afterward.")}</p>}
          {apps && apps.length > 0 && (
            <p>
              {plural(
                apps.length,
                "{apps} closes and opens again without Netwend, so save your work there first.",
                "{apps} close and open again without Netwend, so save your work in them first.",
                { apps: list(apps) },
              )}
            </p>
          )}
        </>
      }
    >
      {busy && (
        <div className="mt-4 px-5">
          <p className="text-[0.78125rem] text-fg-2 tabular-nums" role="status">
            {progress}
          </p>
          <div
            role="progressbar"
            aria-label={t("Download")}
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={percent ?? undefined}
            className="mt-2 h-1 overflow-hidden rounded-full bg-bg-4"
          >
            <div className="h-full rounded-full bg-accent transition-[width] duration-150" style={{ width: `${percent ?? 0}%` }} />
          </div>
        </div>
      )}
      {failure && (
        <div className="mt-4 px-5 text-[0.78125rem] leading-relaxed" role="alert">
          <p className="text-bad">{t("The update didn't install")}</p>
          <p className="selectable mt-1 font-mono text-[0.75rem] break-words text-fg-2">{fromBackend(failure)}</p>
          <p className="mt-1 text-fg-2">{t("You can still download it from its page on GitHub.")}</p>
        </div>
      )}
      <DialogButtons
        aside={
          <button type="button" onClick={openPage} className="inline-flex items-center gap-1.5 rounded-sm text-[0.78125rem] text-fg-2 transition-colors hover:text-fg">
            {failure ? t("Open its page") : t("What's new")}
            <ExternalLink className="size-3.5 text-fg-3" aria-hidden />
          </button>
        }
      >
        <Button disabled={busy} onClick={onClose}>
          {t("Later")}
        </Button>
        <Button variant="primary" autoFocus busy={busy} onClick={() => void install()}>
          {failure ? t("Try again") : t("Update and reopen")}
        </Button>
      </DialogButtons>
    </Dialog>
  );
}
