import clsx from "clsx";
import { X } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { t } from "../i18n";
import { EASE } from "../motion";

let openDialogs = 0;

/** Whether a dialog is in front; the window's own shortcuts rest meanwhile. */
export function dialogOpen(): boolean {
  return openDialogs > 0;
}

const FOCUSABLE = 'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

/**
 * Every dialog in the app: a panel over a dimmed window, drawn on the page
 * itself. While it is open the window behind can't be reached, Tab stays
 * inside, and closing puts the focus back where it was. Escape and the
 * backdrop close it, except while `busy`.
 */
export function Dialog({
  open,
  title,
  description,
  onClose,
  busy = false,
  alert = false,
  closeButton = false,
  wide = false,
  children,
}: {
  open: boolean;
  title: string;
  /** Read out with the title; a paragraph or a few. */
  description?: ReactNode;
  onClose(): void;
  /** Something is running that closing would leave half done. */
  busy?: boolean;
  /** A question that needs an answer, announced at once. */
  alert?: boolean;
  closeButton?: boolean;
  /** Room for a list, as when picking apps. */
  wide?: boolean;
  children: ReactNode;
}) {
  return createPortal(
    <AnimatePresence>
      {open && (
        <Shell title={title} description={description} onClose={onClose} busy={busy} alert={alert} closeButton={closeButton} wide={wide}>
          {children}
        </Shell>
      )}
    </AnimatePresence>,
    document.body,
  );
}

function Shell({
  title,
  description,
  onClose,
  busy,
  alert,
  closeButton,
  wide,
  children,
}: {
  title: string;
  description?: ReactNode;
  onClose(): void;
  busy: boolean;
  alert: boolean;
  closeButton: boolean;
  wide: boolean;
  children: ReactNode;
}) {
  const id = useId();
  const panel = useRef<HTMLDivElement>(null);
  // Read while rendering: A button inside may take the focus as it mounts.
  const [before] = useState(() => document.activeElement as HTMLElement | null);
  const live = useRef({ onClose, busy });
  live.current = { onClose, busy };

  useEffect(() => {
    const root = document.getElementById("root");
    openDialogs += 1;
    root?.setAttribute("inert", "");
    // A button or a field inside may have asked for the focus. Otherwise the
    // panel itself takes it, without scrolling, so a tall dialog opens at its top.
    if (panel.current && !panel.current.contains(document.activeElement)) panel.current.focus({ preventScroll: true });
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        if (!live.current.busy) live.current.onClose();
        return;
      }
      if (event.key !== "Tab" || !panel.current) return;
      const items = [...panel.current.querySelectorAll<HTMLElement>(FOCUSABLE)];
      const first = items[0];
      const last = items[items.length - 1];
      const here = document.activeElement;
      if (!first || !last) {
        event.preventDefault();
        panel.current.focus();
      } else if (event.shiftKey && (here === first || !panel.current.contains(here))) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && (here === last || !panel.current.contains(here))) {
        event.preventDefault();
        first.focus();
      }
    };
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("keydown", onKey);
      openDialogs -= 1;
      if (openDialogs === 0) root?.removeAttribute("inert");
      if (before?.isConnected) before.focus();
    };
  }, [before]);

  return (
    <motion.div
      className="fixed inset-0 z-50 grid place-items-center bg-black/50 p-6 backdrop-blur-[2px]"
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      exit={{ opacity: 0 }}
      transition={{ duration: 0.15 }}
      onMouseDown={(event) => event.target === event.currentTarget && !busy && onClose()}
    >
      <motion.div
        ref={panel}
        tabIndex={-1}
        role={alert ? "alertdialog" : "dialog"}
        aria-modal="true"
        aria-labelledby={`${id}-title`}
        aria-describedby={description ? `${id}-text` : undefined}
        className={clsx(
          // Parts that can't shrink any further scroll together, so nothing is drawn over the buttons in a small window.
          "thin-scroll flex max-h-[86vh] w-full flex-col overflow-x-hidden rounded-xl bg-bg-2 outline-none",
          "shadow-[0_0_0_1px_var(--color-line-2),0_24px_64px_-16px_rgb(0_0_0/0.6)]",
          wide ? "max-w-[460px]" : "max-w-[400px]",
        )}
        initial={{ opacity: 0, y: 8, scale: 0.98 }}
        animate={{ opacity: 1, y: 0, scale: 1 }}
        exit={{ opacity: 0, y: 4, scale: 0.98 }}
        transition={{ duration: 0.18, ease: EASE }}
      >
        <div className="flex items-start justify-between gap-3 px-5 pt-4">
          <h2 id={`${id}-title`} className="text-[0.9375rem] font-medium tracking-[-0.01em]">
            {title}
          </h2>
          {closeButton && (
            <button
              type="button"
              onClick={onClose}
              disabled={busy}
              aria-label={t("Close")}
              className="-mt-0.5 -mr-1.5 grid size-7 shrink-0 place-items-center rounded-md text-fg-3 transition-colors hover:bg-bg-3 hover:text-fg disabled:opacity-45"
            >
              <X className="size-4" aria-hidden />
            </button>
          )}
        </div>
        {description && (
          <div id={`${id}-text`} className="mt-1.5 flex flex-col gap-2 px-5 text-[0.78125rem] leading-relaxed text-fg-2">
            {description}
          </div>
        )}
        {children}
      </motion.div>
    </motion.div>
  );
}

/** The answers to a question, at the dialog's lower right; `aside` sits at the left. */
export function DialogButtons({ children, aside }: { children: ReactNode; aside?: ReactNode }) {
  return (
    <div className="mt-5 flex flex-wrap items-center justify-end gap-2 px-5 pb-5">
      {aside && <span className="mr-auto inline-flex min-w-0 items-center">{aside}</span>}
      {children}
    </div>
  );
}

/** Footer row under a list, with a note at the left. */
export function DialogActions({ children, note }: { children: ReactNode; note?: ReactNode }) {
  return (
    <div className="sticky bottom-0 flex shrink-0 items-center gap-2 border-t border-line bg-bg-2 px-5 py-3">
      <span className="min-w-0 flex-1 text-[0.75rem] text-fg-3">{note}</span>
      {children}
    </div>
  );
}
