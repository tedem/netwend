import { t } from "../i18n";
import { Dialog, DialogButtons } from "./Dialog";
import { Button } from "./ui";

/** Asked once after installing. Closing it leaves the DNS servers as they are. */
export function FirstDnsDialog({ open, onAnswer }: { open: boolean; onAnswer(change: boolean): void }) {
  return (
    <Dialog
      alert
      open={open}
      onClose={() => onAnswer(false)}
      title={t("Change your DNS servers?")}
      description={
        <>
          <p>{t("DNS servers turn the names of sites into addresses. Some networks filter names through their own.")}</p>
          <p className="mt-2">{t("You choose the servers on the DNS screen, normally or over HTTPS. Nothing changes before that, and you can go back there at any time.")}</p>
        </>
      }
    >
      <DialogButtons>
        <Button onClick={() => onAnswer(false)}>{t("Keep them")}</Button>
        <Button variant="primary" autoFocus onClick={() => onAnswer(true)}>
          {t("Choose servers")}
        </Button>
      </DialogButtons>
    </Dialog>
  );
}
