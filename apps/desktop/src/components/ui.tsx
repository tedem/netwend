import clsx from "clsx";
import { Check, Copy, LoaderCircle } from "lucide-react";
import { AnimatePresence, motion, useSpring, useTransform } from "motion/react";
import { useEffect, useId, useLayoutEffect, useRef, useState, type ButtonHTMLAttributes, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { t } from "../i18n";
import { palette } from "../palette";

type Variant = "primary" | "secondary" | "ghost" | "danger";

const variants: Record<Variant, string> = {
  primary: "bg-accent text-bg-0 hover:bg-accent-hi font-medium",
  secondary: "bg-bg-3 text-fg hover:bg-bg-4 shadow-[inset_0_0_0_1px_var(--color-line)]",
  ghost: "text-fg-2 hover:bg-bg-3 hover:text-fg",
  danger: "text-bad hover:bg-bad/10",
};

/** Every button in the app. `busy` shows a spinner and blocks presses. */
export function Button({
  variant = "secondary",
  size = "md",
  busy = false,
  className,
  children,
  disabled,
  ...rest
}: ButtonHTMLAttributes<HTMLButtonElement> & { variant?: Variant; size?: "sm" | "md"; busy?: boolean }) {
  return (
    <button
      {...rest}
      disabled={disabled || busy}
      className={clsx(
        "inline-flex shrink-0 items-center justify-center gap-1.5 rounded-md whitespace-nowrap select-none",
        "transition-[background-color,color,transform,opacity] duration-150 ease-out active:scale-[0.97]",
        "disabled:pointer-events-none disabled:opacity-45",
        size === "sm" ? "h-7 px-2.5 text-[12px]" : "h-8 px-3 text-[13px]",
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
  children,
  className,
  ...rest
}: ButtonHTMLAttributes<HTMLButtonElement> & { label: string }) {
  return (
    <Tooltip text={label}>
      <button
        {...rest}
        aria-label={label}
        className={clsx(
          "grid size-8 shrink-0 place-items-center rounded-md text-fg-2 transition-[background-color,color,transform] duration-150",
          "hover:bg-bg-3 hover:text-fg active:scale-[0.94] disabled:pointer-events-none disabled:opacity-45",
          className,
        )}
      >
        {children}
      </button>
    </Tooltip>
  );
}

/** Space kept between a tooltip and the window's edges. */
const EDGE = 8;

/**
 * A short label that appears above its child on hover or keyboard focus.
 * It is placed on the page itself and kept inside the window: moved in from
 * the sides, and below the child when there is no room above.
 */
export function Tooltip({ text, children, side = "top" }: { text: ReactNode; children: ReactNode; side?: "top" | "bottom" }) {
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
    const centre = target.left + target.width / 2 - box.width / 2;
    const left = Math.min(Math.max(EDGE, centre), window.innerWidth - EDGE - box.width);
    const top = below ? target.bottom + gap : target.top - gap - box.height;
    setPlace({ left, top: Math.max(EDGE, top), below });
  }, [open, side, text]);

  return (
    <span
      ref={anchor}
      className="relative inline-flex"
      onPointerEnter={show}
      onPointerLeave={hide}
      onFocus={show}
      onBlur={hide}
      aria-describedby={open ? id : undefined}
    >
      {children}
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
              className={clsx(
                "pointer-events-none fixed z-[60] w-max rounded-md bg-bg-4 px-2 py-1",
                "text-[11.5px] leading-snug text-fg shadow-[0_0_0_1px_var(--color-line-2),0_8px_24px_-8px_rgb(0_0_0/0.6)]",
              )}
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

/** Copies `value` and confirms with a tick. */
export function CopyButton({ value, label }: { value: string; label?: string }) {
  const [copied, setCopied] = useState(false);
  return (
    <IconButton
      label={copied ? t("Copied") : (label ?? t("Copy"))}
      className="size-6"
      onClick={() => {
        void navigator.clipboard.writeText(value).then(() => {
          setCopied(true);
          window.setTimeout(() => setCopied(false), 1200);
        });
      }}
    >
      {copied ? <Check className="size-3.5 text-ok" aria-hidden /> : <Copy className="size-3.5" aria-hidden />}
    </IconButton>
  );
}

/** A number that eases to each new value instead of jumping. */
export function AnimatedNumber({ value, suffix = "" }: { value: number; suffix?: string }) {
  const spring = useSpring(value, { stiffness: 140, damping: 22 });
  const text = useTransform(spring, (current) => `${Math.round(current)}${suffix}`);
  useEffect(() => spring.set(value), [spring, value]);
  return <motion.span className="tabular">{text}</motion.span>;
}

/** A dot in a state colour; `pulse` breathes a ring around it. */
export function StatusDot({ color, pulse = false, size = 8 }: { color: string; pulse?: boolean; size?: number }) {
  return (
    <span className="relative inline-flex shrink-0" style={{ width: size, height: size }} aria-hidden>
      {pulse && (
        <span className="absolute inset-0 animate-ping rounded-full opacity-50" style={{ background: color }} />
      )}
      <span className="relative size-full rounded-full transition-colors duration-500" style={{ background: color }} />
    </span>
  );
}

/** Latency over the last checks. Failures break the line; nothing is drawn for fewer than two points. */
export function Sparkline({ values, color, width = 56, height = 16 }: { values: (number | null)[]; color: string; width?: number; height?: number }) {
  const known = values.filter((value): value is number => value !== null);
  if (values.length < 2 || known.length === 0) return <span style={{ width }} className="inline-block" />;
  const max = Math.max(...known);
  const min = Math.min(...known);
  const range = Math.max(1, max - min);
  const step = width / (values.length - 1);
  const parts: string[] = [];
  let open = false;
  values.forEach((value, index) => {
    if (value === null) {
      open = false;
      return;
    }
    const x = (index * step).toFixed(1);
    const y = (height - 2 - ((value - min) / range) * (height - 4)).toFixed(1);
    parts.push(`${open ? "L" : "M"}${x} ${y}`);
    open = true;
  });
  const lastValue = values[values.length - 1];
  return (
    <svg width={width} height={height} viewBox={`0 0 ${width} ${height}`} aria-hidden className="shrink-0 overflow-visible">
      <path d={parts.join(" ")} fill="none" style={{ stroke: color }} strokeOpacity={0.75} strokeWidth={1.25} strokeLinejoin="round" strokeLinecap="round" />
      {lastValue !== null && (
        <circle cx={width} cy={height - 2 - ((lastValue - min) / range) * (height - 4)} r={1.75} style={{ fill: color }} />
      )}
    </svg>
  );
}

/** Monospaced technical value. */
export function Mono({ children, className }: { children: ReactNode; className?: string }) {
  return <span className={clsx("selectable font-mono text-[12px] text-fg-2", className)}>{children}</span>;
}

export function PageHeader({ title, description, actions }: { title: string; description?: string; actions?: ReactNode }) {
  return (
    <header className="mb-5 flex items-end justify-between gap-4">
      <div>
        <h1 className="text-[22px] leading-7 font-medium tracking-[-0.02em]">{title}</h1>
        {description && <p className="mt-1 max-w-[58ch] text-[13px] text-fg-3">{description}</p>}
      </div>
      {actions}
    </header>
  );
}

export function SectionLabel({ children, aside }: { children: ReactNode; aside?: ReactNode }) {
  return (
    <div className="mb-2 flex h-5 items-center justify-between gap-3">
      <h2 className="text-[12px] font-medium text-fg-3">{children}</h2>
      {aside}
    </div>
  );
}

/** The route the mark draws, an N from an open node to a lit one (24-unit grid). */
const MARK_ROUTE = "M7.5 16.6V10.3Q7.5 7.6 9.4 9.6L14.6 15Q16.5 17 16.5 14.3V7.4";

/**
 * Netwend's mark: an N drawn as one route, leaving an open node and arriving
 * at a lit one. With `live`, a pulse of light runs along it like light down a
 * fibre.
 */
export function Logomark({ className, live = false }: { className?: string; live?: boolean }) {
  const id = useId().replace(/:/g, "");
  return (
    <svg viewBox="0 0 24 24" className={className} aria-hidden fill="none">
      <defs>
        <linearGradient id={`${id}t`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#1b2542" />
          <stop offset="1" stopColor={palette.ink} />
        </linearGradient>
        <linearGradient id={`${id}r`} x1="7.5" y1="17" x2="16.5" y2="7" gradientUnits="userSpaceOnUse">
          <stop offset="0" stopColor={palette.tide} />
          <stop offset="1" stopColor={palette.accent} />
        </linearGradient>
      </defs>
      <rect x="0.5" y="0.5" width="23" height="23" rx="6.5" fill={`url(#${id}t)`} stroke="rgb(190 205 255 / 0.14)" />
      <path d={MARK_ROUTE} stroke={`url(#${id}r)`} strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" />
      {live && (
        <path
          d={MARK_ROUTE}
          pathLength={100}
          stroke="#f4f7ff"
          strokeWidth="1.1"
          strokeLinecap="round"
          strokeLinejoin="round"
          className="mark-pulse motion-reduce:hidden"
        />
      )}
      <circle cx="7.5" cy="16.6" r="1.35" fill={palette.ink} stroke={palette.tide} strokeWidth="0.9" />
      <circle cx="16.5" cy="7.4" r="2.6" fill={palette.accent} fillOpacity="0.2" />
      <circle cx="16.5" cy="7.4" r="1.5" fill="#eef1ff" />
    </svg>
  );
}
