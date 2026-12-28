import clsx from "clsx";
import { motion } from "motion/react";
import { useId, type CSSProperties, type ReactNode } from "react";
import type { LucideIcon } from "lucide-react";
import { percent } from "../format";
import { t } from "../i18n";
import { radioKeys } from "./ui";

/** The raised piece under the chosen segment. */
const RAISED = "absolute inset-0 rounded-full bg-raised shadow-[0_1px_3px_rgb(0_0_0/0.18)]";

/** A group of settings on one surface, with a line between them. */
export function Panel({ children }: { children: ReactNode }) {
  return (
    <div className="card px-5 [&>*+*]:border-t [&>*+*]:border-line">
      {children}
    </div>
  );
}

/** A setting: what it is, and its control. */
export function Row({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) {
  return (
    <div className="flex min-h-14 items-center gap-3.5 py-3">
      <div className="min-w-0 flex-1 pr-3">
        <p className="text-[0.875rem] text-fg">{label}</p>
        {hint && <p className="mt-0.5 text-[0.75rem] text-fg-3">{hint}</p>}
      </div>
      {children}
    </div>
  );
}

/** A few choices side by side. */
export function Segmented<T extends string>({
  label,
  value,
  options,
  onChange,
}: {
  label: string;
  value: T;
  options: { value: T; label: string; icon?: LucideIcon }[];
  onChange(value: T): void;
}) {
  const id = useId();
  return (
    <div role="radiogroup" aria-label={label} onKeyDown={radioKeys} className="flex shrink-0 rounded-full bg-fill p-[3px]">
      {options.map(({ value: option, label: text, icon: Icon }) => {
        const on = option === value;
        return (
          <button
            key={option}
            type="button"
            role="radio"
            aria-checked={on}
            tabIndex={on ? 0 : -1}
            onClick={() => onChange(option)}
            className={clsx(
              "relative flex h-7 items-center gap-1.5 rounded-full px-3.5 text-[0.8125rem] transition-colors",
              on ? "font-medium text-fg" : "text-fg-2 hover:text-fg",
            )}
          >
            {on && (
              <motion.span
                layoutId={`segment-${id}`}
                className={RAISED}
                transition={{ type: "spring", stiffness: 520, damping: 42 }}
              />
            )}
            {Icon && <Icon className="relative size-3.5" strokeWidth={1.75} aria-hidden />}
            <span className="relative">{text}</span>
          </button>
        );
      })}
    </div>
  );
}

export function Choices<T extends string>({
  label,
  value,
  options,
  onChange,
}: {
  label: string;
  value: T;
  options: { value: T; label: string; hint: string }[];
  onChange(value: T): void;
}) {
  return (
    <div role="radiogroup" aria-label={label} onKeyDown={radioKeys} className="py-1.5">
      {options.map((option) => {
        const on = option.value === value;
        return (
          <button
            key={option.value}
            type="button"
            role="radio"
            aria-checked={on}
            tabIndex={on ? 0 : -1}
            onClick={() => onChange(option.value)}
            className="group flex w-full items-start gap-3 rounded-md py-2 text-left"
          >
            <span
              className={clsx(
                "mt-0.5 grid size-4 shrink-0 place-items-center rounded-full transition-colors",
                on ? "bg-accent" : "shadow-[inset_0_0_0_1.5px_var(--color-fg-3)] group-hover:shadow-[inset_0_0_0_1.5px_var(--color-fg-2)]",
              )}
              aria-hidden
            >
              {on && <span className="size-1.5 rounded-full bg-on-accent" />}
            </span>
            <span>
              <span className={clsx("block text-[0.875rem]", on ? "text-fg" : "text-fg-2")}>{option.label}</span>
              <span className="block text-[0.75rem] text-fg-3">{option.hint}</span>
            </span>
          </button>
        );
      })}
    </div>
  );
}

const STEPS = [10, 20, 30, 40, 50, 60, 70, 80, 90, 100];

/** Texture strength in steps of ten, with a notch and number at each. */
export function Strength({ value, onChange }: { value: number; onChange(value: number): void }) {
  const current = Math.min(100, Math.max(10, Math.round(value / 10) * 10));
  const at = (step: number) => ((step - 10) / 90) * 100;
  return (
    <div className="w-[312px] shrink-0 px-1.5">
      <div className="relative">
        <input
          type="range"
          min={10}
          max={100}
          step={10}
          value={current}
          aria-label={t("Texture strength")}
          aria-valuetext={percent(current)}
          onChange={(event) => onChange(Number(event.target.value))}
          className="strength relative z-[1] h-5 w-full"
          style={{ "--fill": `${at(current)}%` } as CSSProperties}
        />
        {/* Notches sit under the track, inset by half the thumb so they line up with its stops. */}
        <div className="pointer-events-none absolute inset-x-3 top-1/2 h-0" aria-hidden>
          {STEPS.map((step) => (
            <span
              key={step}
              className={clsx("absolute top-[6px] h-1.5 w-px -translate-x-1/2", step <= current ? "bg-accent" : "bg-fg-3/50")}
              style={{ left: `${at(step)}%` }}
            />
          ))}
        </div>
      </div>
      <div className="relative mx-3 mt-1.5 h-3.5" aria-hidden>
        {STEPS.map((step) => (
          <button
            key={step}
            type="button"
            tabIndex={-1}
            onClick={() => onChange(step)}
            className={clsx(
              "absolute -translate-x-1/2  text-[0.6875rem] leading-none tabular transition-colors",
              step === current ? "text-fg" : "text-fg-3 hover:text-fg-2",
            )}
            style={{ left: `${at(step)}%` }}
          >
            {step}
          </button>
        ))}
      </div>
    </div>
  );
}

export function Switch({ checked, disabled, onChange, label }: { checked: boolean; disabled?: boolean; onChange(): void; label: string }) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      onClick={onChange}
      className={clsx(
        "relative h-[22px] w-[42px] shrink-0 rounded-full transition-colors disabled:opacity-50",
        checked ? "bg-on" : "bg-fill-hi",
      )}
    >
      <motion.span
        className="absolute top-[2px] left-[2px] h-[18px] w-6 rounded-full bg-white shadow-[0_1px_3px_rgb(0_0_0/0.28)]"
        animate={{ x: checked ? 14 : 0 }}
        whileTap={{ scale: 1.12 }}
        transition={{ type: "spring", stiffness: 600, damping: 36 }}
      />
    </button>
  );
}
