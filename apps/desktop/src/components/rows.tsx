import clsx from "clsx";
import { ChevronRight } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useState, type ReactNode } from "react";
import { EASE } from "../motion";

/** A list of rows on one surface, with a line between them. */
export function Rows({ children }: { children: ReactNode }) {
  return (
    <div className="overflow-hidden rounded-lg bg-bg-1 shadow-[inset_0_0_0_1px_var(--color-line)] [&>*+*]:border-t [&>*+*]:border-line">
      {children}
    </div>
  );
}

/**
 * A row that opens to show more under it. `summary` is the row itself, laid
 * out by `className` after the arrow; `children` is what opens.
 */
export function Disclosure({ summary, className, children }: { summary: ReactNode; className: string; children: ReactNode }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        className={clsx("h-10 w-full items-center gap-3 px-3 text-left transition-colors hover:bg-bg-2", className)}
      >
        <ChevronRight className={clsx("size-3.5 shrink-0 text-fg-3 transition-transform duration-200", open && "rotate-90")} aria-hidden />
        {summary}
      </button>
      <AnimatePresence initial={false}>
        {open && (
          <motion.div
            initial={{ height: 0, opacity: 0 }}
            animate={{ height: "auto", opacity: 1 }}
            exit={{ height: 0, opacity: 0 }}
            transition={{ duration: 0.2, ease: EASE }}
            className="overflow-hidden bg-bg-0/60"
          >
            {children}
          </motion.div>
        )}
      </AnimatePresence>
    </>
  );
}
