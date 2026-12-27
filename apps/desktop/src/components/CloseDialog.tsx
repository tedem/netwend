import clsx from "clsx";
import { Check } from "lucide-react";
import { useEffect, useState } from "react";
import { t } from "../i18n";
import { platform } from "../platform";
import { Dialog, DialogButtons } from "./Dialog";
import { Button } from "./ui";

/** Where Netwend's icon lives while the window is closed, by system. */
function whereItStays(): string {
  switch (platform()) {
    case "macos":
      return t("In the menu bar, Netwend stays connected, and the icon brings the window back. Quitting disconnects and puts your settings back.");
    case "windows":
      return t("In the notification area, Netwend stays connected, and the icon brings the window back. Quitting disconnects and puts your settings back.");
    case "linux":
      return t("In the system tray, Netwend stays connected, and the icon brings the window back. Quitting disconnects and puts your settings back.");
  }
}

/**
 * Asked when the close button is pressed and the settings say to ask: keep
 * Netwend running beside the clock, or quit. The answer can be remembered.
 */
export function CloseDialog({
  open,
  busy,
  onAnswer,
  onCancel,
}: {
  open: boolean;
  /** The answer is being saved. */
  busy: boolean;
  onAnswer(quit: boolean, remember: boolean): void;
  onCancel(): void;
}) {
  const [remember, setRemember] = useState(false);
  useEffect(() => {
    if (open) setRemember(false);
  }, [open]);

  return (
    <Dialog alert open={open} busy={busy} onClose={onCancel} title={t("Keep Netwend running?")} description={<p>{whereItStays()}</p>}>
      <label className="mt-4 flex items-center gap-2 px-5 text-[0.78125rem] text-fg-2">
        <button
          type="button"
          role="checkbox"
          aria-checked={remember}
          onClick={() => setRemember(!remember)}
          className={clsx(
            "grid size-4 shrink-0 place-items-center rounded-[4px] transition-colors",
            remember ? "bg-accent text-on-accent" : "shadow-[inset_0_0_0_1.5px_var(--color-fg-3)]",
          )}
        >
          {remember && <Check className="size-3" strokeWidth={3} aria-hidden />}
        </button>
        {t("Remember my choice; change it in Settings")}
      </label>
      <DialogButtons>
        <Button disabled={busy} onClick={() => onAnswer(true, remember)}>
          {t("Quit")}
        </Button>
        <Button variant="primary" autoFocus disabled={busy} onClick={() => onAnswer(false, remember)}>
          {t("Keep running")}
        </Button>
      </DialogButtons>
    </Dialog>
  );
}
