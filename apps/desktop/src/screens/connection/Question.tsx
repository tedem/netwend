import clsx from "clsx";
import type { LucideIcon } from "lucide-react";
import { motion } from "motion/react";
import { useId, type ReactNode } from "react";
import { radioKeys, SectionLabel, StatusDot } from "../../components/ui";
import { t } from "../../i18n";
import { palette } from "../../palette";

export interface Answer<T extends string> {
  value: T;
  label: string;
  /** A word beside the label, such as "Recommended". */
  badge?: string;
  icon: LucideIcon;
  hint: string;
  /** It can't be chosen here; the hint says why. */
  disabled?: boolean;
}

/** A question with a card for each answer. */
export function Question<T extends string>({
  label,
  answers,
  value,
  live,
  aside,
  onChange,
}: {
  label: string;
  answers: Answer<T>[];
  value: T;
  /** The answer that is on now. */
  live: T | undefined;
  aside?: ReactNode;
  onChange(value: T): void;
}) {
  const id = useId();
  return (
    <section aria-labelledby={id} className="shrink-0">
      <SectionLabel aside={aside}>
        <span id={id}>{label}</span>
      </SectionLabel>
      <div role="radiogroup" aria-labelledby={id} onKeyDown={radioKeys} className="grid auto-cols-fr grid-flow-col gap-2">
        {answers.map(({ value: answer, label: name, badge, icon: Icon, hint, disabled }) => {
          const on = answer === value;
          return (
            <button
              key={answer}
              type="button"
              role="radio"
              aria-checked={on}
              tabIndex={on ? 0 : -1}
              disabled={disabled}
              onClick={() => onChange(answer)}
              className={clsx(
                "relative flex flex-col rounded-xl bg-bg-1 px-3.5 py-3 text-left shadow-[inset_0_0_0_1px_var(--color-line)] transition-colors disabled:opacity-55",
                !on && !disabled && "hover:bg-bg-2",
              )}
            >
              {on && (
                <motion.span
                  layoutId={`answer-${id}`}
                  className="absolute inset-0 rounded-xl bg-accent/8 shadow-[inset_0_0_0_1.5px_var(--color-accent)]"
                  transition={{ type: "spring", stiffness: 520, damping: 42 }}
                />
              )}
              <span className="relative flex w-full items-center gap-2">
                <Icon className={clsx("size-4 shrink-0", on ? "text-accent" : "text-fg-3")} strokeWidth={1.75} aria-hidden />
                <span className="truncate text-[0.8125rem] font-medium">{name}</span>
                {badge && <span className="shrink-0 rounded bg-accent/12 px-1.5 py-px text-[0.65625rem] text-accent">{badge}</span>}
                {live === answer && (
                  <span className="ml-auto flex shrink-0">
                    <StatusDot color={palette.ok} size={6} />
                    <span className="sr-only">{t("(on now)")}</span>
                  </span>
                )}
              </span>
              <span className="relative mt-1 line-clamp-3 text-[0.75rem] leading-snug text-fg-3">{hint}</span>
            </button>
          );
        })}
      </div>
    </section>
  );
}
