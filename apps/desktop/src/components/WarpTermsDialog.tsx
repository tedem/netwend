import { ExternalLink } from "lucide-react";
import { t } from "../i18n";
import { Dialog, DialogButtons } from "./Dialog";
import { Button } from "./ui";

/**
 * Asked before the built-in WARP client registers with Cloudflare, which
 * accepts Cloudflare's terms. Nothing is sent until the user agrees.
 */
export function WarpTermsDialog({
  open,
  apps,
  busy,
  onOpenTerms,
  onAgree,
  onCancel,
}: {
  open: boolean;
  /** Only the chosen apps connect, not all that follow the system's proxy settings. */
  apps: boolean;
  busy: boolean;
  onOpenTerms(): void;
  onAgree(): void;
  onCancel(): void;
}) {
  return (
    <Dialog
      alert
      open={open}
      busy={busy}
      onClose={onCancel}
      title={t("Turn on Netwend Tunnel?")}
      description={
        <>
          <p>
            {apps
              ? t("Netwend Tunnel connects your chosen apps through Cloudflare's WARP network, without the WARP app.")
              : t("Netwend Tunnel connects browsers and apps that follow the system's proxy settings through Cloudflare's WARP network, without the WARP app.")}{" "}
            {t("It needs a WARP registration of its own: an anonymous device that Netwend creates with Cloudflare once and keeps in its data folder.")}
          </p>
          <p>{t("Registering accepts Cloudflare's terms. Cloudflare can stop serving Netwend Tunnel at any time.")}</p>
        </>
      }
    >
      <DialogButtons
        aside={
          <button type="button" onClick={onOpenTerms} className="inline-flex items-center gap-1.5 rounded-sm text-[0.78125rem] text-accent hover:underline">
            {t("Read Cloudflare's terms")}
            <ExternalLink className="size-3.5" aria-hidden />
          </button>
        }
      >
        <Button onClick={onCancel} disabled={busy}>
          {t("Cancel")}
        </Button>
        <Button variant="primary" autoFocus onClick={onAgree} busy={busy}>
          {busy ? t("Registering...") : t("Agree and register")}
        </Button>
      </DialogButtons>
    </Dialog>
  );
}
