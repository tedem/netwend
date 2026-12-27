import { list } from "../format";
import { plural, t } from "../i18n";
import { Dialog, DialogButtons } from "./Dialog";
import { Button } from "./ui";

/**
 * Asked when Netwend is quit while apps are open through its route: They
 * can't connect once it is gone, so they can be restarted without it first.
 */
export function QuitDialog({
  apps,
  busy,
  onAnswer,
  onCancel,
}: {
  apps: string[] | null;
  busy: boolean;
  onAnswer(restart: boolean): void;
  onCancel(): void;
}) {
  const names = apps ?? [];
  return (
    <Dialog
      alert
      open={apps !== null}
      busy={busy}
      onClose={onCancel}
      title={t("Restart {apps} before quitting?", { apps: list(names) })}
      description={
        <p>
          {plural(
            names.length,
            "It's open through Netwend and can't connect once Netwend quits. Restarting closes it and opens it again without Netwend.",
            "They're open through Netwend and can't connect once Netwend quits. Restarting closes them and opens them again without Netwend.",
          )}
        </p>
      }
    >
      <DialogButtons>
        <Button disabled={busy} onClick={onCancel}>
          {t("Cancel")}
        </Button>
        <Button disabled={busy} onClick={() => onAnswer(false)}>
          {t("Quit without restarting")}
        </Button>
        <Button variant="primary" autoFocus busy={busy} onClick={() => onAnswer(true)}>
          {t("Restart and quit")}
        </Button>
      </DialogButtons>
    </Dialog>
  );
}
