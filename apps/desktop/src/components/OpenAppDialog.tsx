import { t } from "../i18n";
import type { AppRule, Backend } from "../types";
import { AppIcon } from "./AppIcon";
import { Dialog, DialogButtons } from "./Dialog";
import { Button } from "./ui";

/**
 * Asked before the first connection with a single chosen app: whether
 * Netwend opens it once connected. The answer is kept in the settings.
 */
export function OpenAppDialog({ backend, app, onAnswer, onCancel }: { backend: Backend; /** Null while there is nothing to ask. */ app: AppRule | null; onAnswer(open: boolean): void; onCancel(): void }) {
  return (
    <Dialog
      alert
      open={app !== null}
      onClose={onCancel}
      title={t("Open {name} when connected?", { name: app?.name ?? "" })}
      description={
        <div className="flex items-start gap-3.5">
          {app && <AppIcon backend={backend} name={app.name} path={app.executable} className="size-12" />}
          <p>{t("Netwend can open it for you each time you connect. It remembers your answer, and you can change it in Settings.")}</p>
        </div>
      }
    >
      <DialogButtons>
        <Button onClick={() => onAnswer(false)}>{t("Don't open it")}</Button>
        <Button variant="primary" autoFocus onClick={() => onAnswer(true)}>
          {t("Open it")}
        </Button>
      </DialogButtons>
    </Dialog>
  );
}
