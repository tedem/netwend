import { useEffect } from "react";
import { AnimatePresence, motion } from "motion/react";
import { ExternalLink } from "lucide-react";
import { t } from "../i18n";
import type { Mode, Profile, Snapshot } from "../types";
import { Button } from "./ui";

/**
 * Whether WARP can carry a profile of this mode here: the WARP app carries
 * every profile, Netwend Tunnel only those with chosen apps, on Cloudflare's
 * network through the built-in client or out through the user's own way.
 */
export function warpAvailable(snapshot: Snapshot, mode: Mode): boolean {
  return snapshot.warpInstalled || (mode === "application" && (snapshot.warpBuiltin || snapshot.tunnelProvider !== "warp"));
}

/** Whether starting `profile` would use the built-in client before it has a registration. */
export function needsWarpTerms(snapshot: Snapshot, profile: Profile | undefined): boolean {
  if (!profile || !snapshot.warpBuiltin || snapshot.warpRegistered || snapshot.tunnelProvider !== "warp") return false;
  return profile.route === "tunnel" || (profile.route === "warp" && profile.mode === "application" && !snapshot.warpInstalled);
}

/**
 * Asked before the built-in WARP client registers with Cloudflare, which
 * accepts Cloudflare's terms. Nothing is sent until the user agrees.
 */
export function WarpTermsDialog({
  open,
  busy,
  onOpenTerms,
  onAgree,
  onCancel,
}: {
  open: boolean;
  busy: boolean;
  onOpenTerms(): void;
  onAgree(): void;
  onCancel(): void;
}) {
  useEffect(() => {
    if (!open) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !busy) onCancel();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, busy]);

  return (
    <AnimatePresence>
      {open && (
        <motion.div
          className="fixed inset-0 z-50 grid place-items-center bg-black/45 p-6 backdrop-blur-[2px]"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          transition={{ duration: 0.15 }}
          onClick={() => !busy && onCancel()}
        >
          <motion.div
            role="alertdialog"
            aria-modal="true"
            aria-labelledby="warp-terms-title"
            aria-describedby="warp-terms-text"
            className="w-full max-w-[400px] rounded-xl bg-bg-2 p-5 shadow-[inset_0_0_0_1px_var(--color-line-2),0_24px_60px_rgb(0_0_0/0.45)]"
            initial={{ opacity: 0, y: 8, scale: 0.98 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: 4, scale: 0.98 }}
            transition={{ duration: 0.18, ease: [0.22, 1, 0.36, 1] }}
            onClick={(event) => event.stopPropagation()}
          >
            <h2 id="warp-terms-title" className="text-[15px] font-medium tracking-[-0.01em]">
              {t("Turn on Netwend Tunnel?")}
            </h2>
            <div id="warp-terms-text" className="mt-1.5 flex flex-col gap-2 text-[12.5px] leading-relaxed text-fg-2">
              <p>
                {t(
                  "Netwend Tunnel connects this profile's apps through Cloudflare's WARP network, without the WARP app. It needs a WARP registration of its own: an anonymous device that Netwend creates with Cloudflare once and keeps in its data folder.",
                )}
              </p>
              <p>{t("Registering accepts Cloudflare's terms. Cloudflare can stop serving Netwend Tunnel at any time.")}</p>
            </div>
            <button
              type="button"
              onClick={onOpenTerms}
              className="mt-3 inline-flex items-center gap-1.5 text-[12.5px] text-accent hover:underline"
            >
              {t("Read Cloudflare's terms")}
              <ExternalLink className="size-3.5" aria-hidden />
            </button>
            <div className="mt-5 flex justify-end gap-2">
              <Button onClick={onCancel} disabled={busy}>
                {t("Cancel")}
              </Button>
              <Button variant="primary" autoFocus onClick={onAgree} disabled={busy}>
                {busy ? t("Registering...") : t("Agree and register")}
              </Button>
            </div>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
}
