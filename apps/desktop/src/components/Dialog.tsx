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
    <div className="fixed inset-0 z-50 grid place-items-center p-6" onMouseDown={(event) => event.target === event.currentTarget && !busy && onClose()}>
      {/* Beside the panel, not around it: The panel has to see the window behind both. */}
      <motion.div
        aria-hidden
        className="pointer-events-none absolute inset-0 bg-black/35"
        initial={{ opacity: 0 }}
        animate={{ opacity: 1 }}
        exit={{ opacity: 0 }}
        transition={{ duration: 0.18 }}
      />
      <motion.div
        ref={panel}
        tabIndex={-1}
        role={alert ? "alertdialog" : "dialog"}
        aria-modal="true"
        aria-labelledby={`${id}-title`}
        aria-describedby={description ? `${id}-text` : undefined}
        className={clsx("glass flex max-h-[86vh] w-full flex-col rounded-3xl outline-none", wide ? "max-w-[460px]" : "max-w-[400px]")}
        initial={{ opacity: 0, scale: 0.92 }}
        animate={{ opacity: 1, scale: 1 }}
        exit={{ opacity: 0, scale: 0.96 }}
        transition={{ duration: 0.24, ease: EASE }}
      >
        {/* Parts that can't shrink any further scroll together, so nothing is drawn over the buttons in a small window. */}
        <div className="thin-scroll flex min-h-0 flex-col overflow-x-hidden rounded-[inherit]">
          <div className="flex items-start justify-between gap-3 px-6 pt-5">
            <h2 id={`${id}-title`} className="text-[0.9375rem] leading-5 font-semibold">
              {title}
            </h2>
            {closeButton && (
              <button
                type="button"
                onClick={onClose}
                disabled={busy}
                aria-label={t("Close")}
                className="-mt-1 -mr-2 grid size-7 shrink-0 place-items-center rounded-full bg-fill text-fg-2 transition-colors hover:bg-fill-hi hover:text-fg disabled:opacity-45"
              >
                <X className="size-4" aria-hidden />
              </button>
            )}
          </div>
          {description && (
            <div id={`${id}-text`} className="mt-2 flex flex-col gap-2 px-6 text-[0.8125rem] leading-relaxed text-fg-2">
              {description}
            </div>
          )}
          {children}
        </div>
      </motion.div>
    </div>
  );
}

/** Buttons in a dialog are capsules, in line with its round corners. */
const CAPSULES = "[&>button]:h-9 [&>button]:min-w-24 [&>button]:rounded-full [&>button]:px-4";

/** The answers to a question, at the dialog's lower right; `aside` sits at the left. */
export function DialogButtons({ children, aside }: { children: ReactNode; aside?: ReactNode }) {
  return (
    <div className={clsx("mt-6 flex flex-wrap items-center justify-end gap-2 px-5 pb-5", CAPSULES)}>
      {aside && <span className="mr-auto inline-flex min-w-0 items-center pl-1">{aside}</span>}
      {children}
    </div>
  );
}

/** Footer row under a list, with a note at the left. */
export function DialogActions({ children, note }: { children: ReactNode; note?: ReactNode }) {
  return (
    <div className={clsx("flex shrink-0 items-center gap-2 border-t border-line px-5 py-4", CAPSULES)}>
      <span className="min-w-0 flex-1 pl-1 text-[0.75rem] text-fg-3">{note}</span>
      {children}
    </div>
  );
}
