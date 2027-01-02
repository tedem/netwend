import { t } from "../i18n";
import { platform } from "../platform";
import { Dialog, DialogButtons } from "./Dialog";
import { Button } from "./ui";

/** Asked before the DNS servers change, where Netwend can have them asked over HTTPS. */
export function EncryptDnsDialog({ open, onAnswer, onCancel }: { open: boolean; onAnswer(encrypt: boolean): void; onCancel(): void }) {
  return (
    <Dialog
      alert
      open={open}
      onClose={onCancel}
      title={t("Use these servers normally or over HTTPS?")}
      description={
        <>
          <p>{t("Over HTTPS, your network can't see which names this computer looks up, or change the answers.")}</p>
          <p className="mt-2">
            {platform() === "macos"
              ? t("For HTTPS, System Settings opens, and you install a profile there.")
              : t("If HTTPS is blocked on your network, Windows goes back to asking without encryption.")}
          </p>
        </>
      }
    >
      <DialogButtons>
        <Button onClick={() => onAnswer(false)}>{t("Normal")}</Button>
        <Button variant="primary" autoFocus onClick={() => onAnswer(true)}>
          {t("Over HTTPS")}
        </Button>
      </DialogButtons>
    </Dialog>
  );
}
