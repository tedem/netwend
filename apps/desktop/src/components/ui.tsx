import clsx from "clsx";
import { Check, Copy, LoaderCircle } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import {
  cloneElement,
  isValidElement,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  type ButtonHTMLAttributes,
  type KeyboardEvent,
  type ReactElement,
  type ReactNode,
  type Ref,
} from "react";
import { createPortal } from "react-dom";
import { t } from "../i18n";

/** A text field: a fill that reads on content and on glass alike. */
export const inputClass =
  "h-8 rounded-md bg-fill text-[0.8125rem] text-fg outline-none placeholder:text-fg-3 focus:shadow-[0_0_0_3px_var(--color-focus)] disabled:opacity-50";

/**
 * Arrow keys for a `role="radiogroup"`: They move to the next choice and
 * choose it, as in a group of native radio buttons. Give the chosen radio
 * `tabIndex={0}` and the others `-1`, so Tab enters the group once.
 */
export function radioKeys(event: KeyboardEvent<HTMLElement>) {
  const step =
    event.key === "ArrowRight" || event.key === "ArrowDown" ? 1 : event.key === "ArrowLeft" || event.key === "ArrowUp" ? -1 : 0;
  if (step === 0 && event.key !== "Home" && event.key !== "End") return;
  const radios = [...event.currentTarget.querySelectorAll<HTMLElement>('[role="radio"]:not(:disabled)')];
  const index = radios.indexOf(document.activeElement as HTMLElement);
  if (index < 0) return;
  event.preventDefault();
  const next = event.key === "Home" ? radios[0] : event.key === "End" ? radios[radios.length - 1] : radios[(index + step + radios.length) % radios.length];
  next.focus();
  next.click();
}

type Variant = "primary" | "secondary" | "ghost" | "danger";

const variants: Record<Variant, string> = {
  primary: "lit text-white font-semibold",
  secondary: "lifted text-fg",
  ghost: "text-fg-2 hover:bg-fill hover:text-fg",
  danger: "bg-bad/10 text-bad hover:bg-bad/18",
};

/** Every button on content and in dialogs. `busy` shows a spinner and blocks presses. */
export function Button({
  variant = "secondary",
  size = "md",
  busy = false,
  className,
  children,
  disabled,
  ...rest
}: ButtonHTMLAttributes<HTMLButtonElement> & { ref?: Ref<HTMLButtonElement>; variant?: Variant; size?: "sm" | "md" | "lg"; busy?: boolean }) {
  return (
    <button
      type="button"
      {...rest}
      disabled={disabled || busy}
      className={clsx(
        "inline-flex shrink-0 items-center justify-center gap-1.5 whitespace-nowrap select-none",
        "transition-[background-color,box-shadow,color,transform,opacity] duration-150 ease-out active:scale-[0.97]",
        "disabled:pointer-events-none disabled:opacity-45",
        size === "sm" ? "h-7 rounded-full px-3 text-[0.75rem]" : size === "md" ? "h-8 rounded-full px-4 text-[0.8125rem]" : "h-10 gap-2 rounded-full px-5 text-[0.875rem] font-medium",
        variants[variant],
        className,
      )}
    >
      {busy && <LoaderCircle className="size-3.5 animate-spin" aria-hidden />}
      {children}
    </button>
  );
}

/** A square button with only an icon; the label goes to the tooltip and screen readers. */
export function IconButton({
  label,
  side,
  children,
  className,
  ...rest
}: ButtonHTMLAttributes<HTMLButtonElement> & { ref?: Ref<HTMLButtonElement>; label: string; side?: "top" | "bottom" }) {
  return (
    <Tooltip text={label} side={side}>
      <button
        type="button"
        {...rest}
        aria-label={label}
        className={clsx(
          "grid size-8 shrink-0 place-items-center rounded-full text-fg-2 transition-[background-color,color,transform] duration-150",
          "hover:bg-fill hover:text-fg active:scale-[0.94] disabled:pointer-events-none disabled:opacity-45",
          className,
        )}
      >
        {children}
      </button>
    </Tooltip>
  );
}

/**
 * A screen: a calm column that scrolls the full height of the window, under
 * the bar with the tabs.
 */
export function Page({ title, children }: { title: string; children: ReactNode }) {
  const scroller = useRef<HTMLDivElement>(null);
  const [under, setUnder] = useState(false);
  return (
    <div className="relative h-full">
      <h1 className="sr-only">{title}</h1>
      <div ref={scroller} onScroll={() => setUnder((scroller.current?.scrollTop ?? 0) > 2)} className="thin-scroll h-full overflow-x-hidden [scrollbar-gutter:stable_both-edges]">
        <div className="mx-auto flex min-h-full w-full max-w-[824px] flex-col px-8 pt-[84px] pb-7">{children}</div>
      </div>
      <div aria-hidden className={clsx("edge-top", under ? "opacity-100" : "opacity-0")} />
    </div>
  );
}

/** Space kept between a tooltip and the window's edges. */
const EDGE = 8;

/**
 * A short label that appears above its child on hover or keyboard focus.
 * It is placed on the page itself and kept inside the window: moved in from
 * the sides, and below the child when there is no room above.
 */
export function Tooltip({
  text,
  children,
  side = "top",
  className,
}: {
  text: ReactNode;
  children: ReactNode;
  side?: "top" | "bottom";
  /** For the wrapper around the child, when it has to stretch. */
  className?: string;
}) {
  const [open, setOpen] = useState(false);
  const [place, setPlace] = useState<{ left: number; top: number; below: boolean } | null>(null);
  const timer = useRef(0);
  const anchor = useRef<HTMLSpanElement>(null);
  const tip = useRef<HTMLSpanElement>(null);
  const id = useId();
  const show = () => {
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => setOpen(true), 350);
  };
  const hide = () => {
    window.clearTimeout(timer.current);
    setOpen(false);
    setPlace(null);
  };
  useEffect(() => () => window.clearTimeout(timer.current), []);

  // Measured once it is drawn, then moved to where it fits.
  useLayoutEffect(() => {
    if (!open || !anchor.current || !tip.current) return;
    const target = anchor.current.getBoundingClientRect();
    const box = tip.current.getBoundingClientRect();
    const gap = 6;
    const roomAbove = target.top - gap - box.height >= EDGE;
    const roomBelow = target.bottom + gap + box.height <= window.innerHeight - EDGE;
    const below = side === "bottom" ? roomBelow || !roomAbove : !roomAbove && roomBelow;
    const center = target.left + target.width / 2 - box.width / 2;
    const left = Math.min(Math.max(EDGE, center), window.innerWidth - EDGE - box.width);
    const top = below ? target.bottom + gap : target.top - gap - box.height;
    setPlace({ left, top: Math.max(EDGE, top), below });
  }, [open, side, text]);

  return (
    <span
      ref={anchor}
      className={clsx("relative inline-flex", className)}
      onPointerEnter={show}
      onPointerLeave={hide}
      onFocus={show}
      onBlur={hide}
    >
      {/* The child itself is described, so a screen reader reads the tip with it. */}
      {open && isValidElement(children) ? cloneElement(children as ReactElement<{ "aria-describedby"?: string }>, { "aria-describedby": id }) : children}
      {createPortal(
        <AnimatePresence>
          {open && (
            <motion.span
              ref={tip}
              id={id}
              role="tooltip"
              initial={{ opacity: 0, y: place?.below ? -3 : 3 }}
              animate={{ opacity: place ? 1 : 0, y: 0 }}
              exit={{ opacity: 0 }}
              transition={{ duration: 0.12 }}
              style={{ left: place?.left ?? 0, top: place?.top ?? 0, maxWidth: `min(16rem, calc(100vw - ${EDGE * 2}px))` }}
              className="glass pointer-events-none fixed z-[60] w-max rounded-lg px-2.5 py-1.5 text-[0.75rem] leading-snug text-fg"
            >
              {text}
            </motion.span>
          )}
        </AnimatePresence>,
        document.body,
      )}
    </span>
  );
}

/** Puts `text` on the clipboard; false when the system refused. */
async function copy(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    return false;
  }
}

/** Whether a copy just happened, for a tick that goes away by itself. */
function useCopied(): [boolean, (text: string) => void] {
  const [copied, setCopied] = useState(false);
  const timer = useRef(0);
  useEffect(() => () => window.clearTimeout(timer.current), []);
  return [
    copied,
    (text) =>
      void copy(text).then((done) => {
        if (!done) return;
        setCopied(true);
        window.clearTimeout(timer.current);
        timer.current = window.setTimeout(() => setCopied(false), 1200);
      }),
  ];
}

/** Copies `value` and confirms with a tick. */
export function CopyButton({ value, label }: { value: string; label?: string }) {
  const [copied, run] = useCopied();
  return (
    <IconButton label={copied ? t("Copied") : (label ?? t("Copy"))} className="size-6" onClick={() => run(value)}>
      {copied ? <Check className="size-3.5 text-ok" aria-hidden /> : <Copy className="size-3.5" aria-hidden />}
    </IconButton>
  );
}

/** Copies a whole result as plain text, written when the button is pressed. */
export function CopyReport({ text, disabled, label, size = "sm", variant = "ghost" }: { text(): string; disabled?: boolean; label?: string; size?: "sm" | "lg"; variant?: Variant }) {
  const [copied, run] = useCopied();
  return (
    <Button size={size} variant={variant} disabled={disabled} onClick={() => run(text())}>
      {copied ? <Check className="size-3.5 text-ok" aria-hidden /> : <Copy className="size-3.5" aria-hidden />}
      <span aria-live="polite">{copied ? t("Copied") : (label ?? t("Copy report"))}</span>
    </Button>
  );
}

/** What a screen is about, in large type, with what else matters at its right. */
export function Lead({ over, title, under, children }: { over: ReactNode; title: ReactNode; under?: ReactNode; children?: ReactNode }) {
  return (
    <div className="flex flex-wrap items-end justify-between gap-x-8 gap-y-4">
      <div className="min-w-0 flex-1">
        <div className="flex min-h-6 items-center gap-2 text-[0.9375rem] text-fg-3">{over}</div>
        <div className="selectable mt-0.5 truncate text-[2.75rem] leading-[1.15] font-semibold tracking-[-0.01em]">{title}</div>
        {under && <div className="mt-1.5 text-[0.9375rem] text-fg-3">{under}</div>}
      </div>
      {children}
    </div>
  );
}

/** A dot in a state color, beside the words that say the state. */
export function StatusDot({ color, size = 8 }: { color: string; size?: number }) {
  return <span className="inline-block shrink-0 rounded-full transition-colors duration-500 forced-color-adjust-none" style={{ width: size, height: size, background: color }} aria-hidden />;
}

/** A technical value, such as an address or a path, that can be selected. */
export function Mono({ children, className }: { children: ReactNode; className?: string }) {
  return <span className={clsx("selectable tabular text-[0.8125rem] text-fg-2", className)}>{children}</span>;
}

/** The heading over a group, with what belongs to it at the right. */
export function SectionLabel({ children, aside }: { children: ReactNode; aside?: ReactNode }) {
  return (
    <div className="mb-2.5 flex min-h-8 items-center justify-between gap-3">
      <h2 className="min-w-0 truncate text-[0.9375rem] font-semibold text-fg">{children}</h2>
      {aside}
    </div>
  );
}
