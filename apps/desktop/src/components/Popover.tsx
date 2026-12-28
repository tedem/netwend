import clsx from "clsx";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent, type ReactNode, type RefObject } from "react";
import { createPortal } from "react-dom";
import { EASE } from "../motion";

/** Space kept between a popover and the window's edges. */
const EDGE = 10;
const GAP = 8;

/**
 * A small panel that belongs to a button: under it, or over it where there is
 * more room, and always inside the window. Escape, Tab out of it, and a press
 * anywhere else close it; the focus goes back to the button.
 */
export function Popover({
  open,
  anchor,
  label,
  role = "dialog",
  className,
  onClose,
  onKeyDown,
  children,
}: {
  open: boolean;
  anchor: RefObject<HTMLElement | null>;
  label: string;
  role?: "dialog" | "menu";
  className?: string;
  onClose(): void;
  onKeyDown?(event: KeyboardEvent<HTMLElement>): void;
  children: ReactNode;
}) {
  return createPortal(
    <AnimatePresence>
      {open && (
        <Panel anchor={anchor} label={label} role={role} className={className} onClose={onClose} onKeyDown={onKeyDown}>
          {children}
        </Panel>
      )}
    </AnimatePresence>,
    document.body,
  );
}

/** What a popover is about, and a line on it. */
export function PopoverHead({ title, children }: { title: string; children?: ReactNode }) {
  return (
    <header>
      <h2 className="text-[0.9375rem] leading-5 font-semibold tracking-[-0.01em]">{title}</h2>
      {children && <p className="mt-1 text-[0.75rem] leading-[1.45] text-fg-3">{children}</p>}
    </header>
  );
}

function Panel({
  anchor,
  label,
  role,
  className,
  onClose,
  onKeyDown,
  children,
}: {
  anchor: RefObject<HTMLElement | null>;
  label: string;
  role: "dialog" | "menu";
  className?: string;
  onClose(): void;
  onKeyDown?(event: KeyboardEvent<HTMLElement>): void;
  children: ReactNode;
}) {
  const panel = useRef<HTMLDivElement>(null);
  const [place, setPlace] = useState<{ left: number; top: number } | null>(null);
  const close = useRef(onClose);
  close.current = onClose;

  // Measured once it is drawn, and again when it or the window changes size.
  useLayoutEffect(() => {
    const move = () => {
      if (!anchor.current || !panel.current) return;
      const target = anchor.current.getBoundingClientRect();
      const { offsetWidth: width, offsetHeight: height } = panel.current;
      const below = window.innerHeight - EDGE - target.bottom - GAP;
      const above = target.top - GAP - EDGE;
      const top = height <= below || below >= above ? target.bottom + GAP : target.top - GAP - height;
      const left = target.left + target.width / 2 - width / 2;
      setPlace({
        left: Math.max(EDGE, Math.min(left, window.innerWidth - EDGE - width)),
        top: Math.max(EDGE, Math.min(top, window.innerHeight - EDGE - height)),
      });
    };
    move();
    const watcher = new ResizeObserver(move);
    if (panel.current) watcher.observe(panel.current);
    window.addEventListener("resize", move);
    window.addEventListener("scroll", move, true);
    return () => {
      watcher.disconnect();
      window.removeEventListener("resize", move);
      window.removeEventListener("scroll", move, true);
    };
  }, [anchor]);

  useEffect(() => {
    const button = anchor.current;
    const box = panel.current;
    const first = box?.querySelector<HTMLElement>("[data-first]");
    (first ?? box)?.focus({ preventScroll: true });
    const onPointer = (event: PointerEvent) => {
      const at = event.target as Node;
      if (!box?.contains(at) && !button?.contains(at)) close.current();
    };
    document.addEventListener("pointerdown", onPointer, true);
    return () => {
      document.removeEventListener("pointerdown", onPointer, true);
      // Only when it is still in here: A press elsewhere has moved it already.
      if (box?.contains(document.activeElement) || document.activeElement === document.body) button?.focus({ preventScroll: true });
    };
  }, [anchor]);

  return (
    <motion.div
      ref={panel}
      role={role}
      aria-label={label}
      tabIndex={-1}
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.preventDefault();
          event.stopPropagation();
          onClose();
        } else onKeyDown?.(event);
      }}
      onBlur={(event) => {
        const to = event.relatedTarget as Node | null;
        if (to && !event.currentTarget.contains(to) && !anchor.current?.contains(to)) onClose();
      }}
      initial={{ opacity: 0, scale: 0.97 }}
      animate={{ opacity: place ? 1 : 0, scale: 1 }}
      exit={{ opacity: 0 }}
      transition={{ duration: 0.14, ease: EASE }}
      style={{ left: place?.left ?? 0, top: place?.top ?? 0 }}
      className={clsx("glass thin-scroll fixed z-40 max-h-[calc(100vh-20px)] rounded-[18px] outline-none", className)}
    >
      {children}
    </motion.div>
  );
}
