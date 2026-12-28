import clsx from "clsx";
import { Check, ChevronDown, type LucideIcon } from "lucide-react";
import { useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { Popover, PopoverHead } from "../../components/Popover";
import { StatusDot } from "../../components/ui";
import { t } from "../../i18n";
import { palette } from "../../palette";

export interface Answer<T extends string> {
  value: T;
  label: string;
  /** A word beside the label, such as "Recommended". */
  badge?: string;
  icon: LucideIcon;
  hint: string;
  /** What it is made of, under the hint. */
  parts?: ReactNode;
  /** It can't be chosen here; the hint says why. */
  disabled?: boolean;
}

/** A question as one button that shows its answer; pressing it opens the others. */
export function Picker<T extends string>({
  label,
  answers,
  value,
  live,
  reading,
  disabled,
  extra,
  onChange,
}: {
  /** The question, for screen readers and over the answers. */
  label: string;
  answers: Answer<T>[];
  value: T;
  /** The answer that is on now. */
  live: T | undefined;
  /** How the one that is on does right now, such as "45 ms". */
  reading?: string;
  disabled: boolean;
  /** One more thing to do, under the answers. */
  extra?: { label: string; icon: LucideIcon; run(): void };
  onChange(value: T): void;
}) {
  const [open, setOpen] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const chosen = answers.find((answer) => answer.value === value) ?? answers[0];

  /** The arrows move between the items, as in the system's own menus. */
  const move = (event: KeyboardEvent<HTMLElement>) => {
    const items = [...event.currentTarget.querySelectorAll<HTMLElement>("[role^=menuitem]:not(:disabled)")];
    const here = items.indexOf(document.activeElement as HTMLElement);
    const next =
      event.key === "ArrowDown" ? (here + 1) % items.length
      : event.key === "ArrowUp" ? (here <= 0 ? items.length : here) - 1
      : event.key === "Home" ? 0
      : event.key === "End" ? items.length - 1
      : null;
    if (next === null) {
      if (event.key === "Tab") setOpen(false);
      return;
    }
    event.preventDefault();
    items[next]?.focus();
  };

  return (
    <>
      <button
        ref={button}
        type="button"
        aria-haspopup="menu"
        aria-expanded={open}
        aria-label={`${label}: ${chosen.label}`}
        disabled={disabled}
        onClick={() => setOpen(!open)}
        onKeyDown={(event) => {
          if (!open && (event.key === "ArrowDown" || event.key === "ArrowUp")) {
            event.preventDefault();
            setOpen(true);
          }
        }}
        className={clsx(
          "flex h-10 items-center gap-[9px] rounded-full pr-[15px] pl-4 lifted text-[0.875rem] font-medium transition-[box-shadow,opacity] disabled:opacity-50",
          open && "shadow-[0_0_0_1.5px_var(--color-accent)]",
        )}
      >
        <chosen.icon className="size-[17px] text-accent" strokeWidth={1.75} aria-hidden />
        {chosen.label}
        <ChevronDown className="size-[15px] text-fg-3" strokeWidth={2.2} aria-hidden />
      </button>
      <Popover open={open} anchor={button} role="menu" label={label} onClose={() => setOpen(false)} onKeyDown={move} className="w-[360px] p-2">
        <div aria-hidden className="px-2.5 pt-2 pb-2.5">
          <PopoverHead title={label} />
        </div>
        <div className="space-y-1">
        {answers.map(({ value: answer, label: name, badge, icon: Icon, hint, parts, disabled: refused }) => {
          const on = answer === value;
          return (
            <button
              key={answer}
              type="button"
              role="menuitemradio"
              aria-checked={on}
              data-first={on || undefined}
              tabIndex={-1}
              disabled={refused}
              onClick={() => {
                setOpen(false);
                onChange(answer);
              }}
              className={clsx(
                "flex w-full items-start gap-3 rounded-xl p-2.5 text-left -outline-offset-2 transition-colors",
                on ? "bg-accent/10 hover:bg-accent/15" : "hover:bg-fill focus:bg-fill disabled:hover:bg-transparent",
              )}
            >
              <span aria-hidden className={clsx("grid size-9 shrink-0 place-items-center rounded-[10px]", on ? "bg-main text-white" : "bg-fill text-accent", refused && "opacity-45")}>
                <Icon className="size-[18px]" strokeWidth={1.75} />
              </span>
              <span className="min-w-0 flex-1">
                <span className="flex min-h-5 flex-wrap items-center gap-x-2">
                  <span className={clsx("text-[0.875rem] leading-5 font-medium", refused && "text-fg-3")}>{name}</span>
                  {live === answer ? (
                    <span className="flex items-center text-[0.75rem] text-fg-2 tabular">
                      <StatusDot color={palette.on} size={6} />
                      <span className="ml-1.5">{t("On now")}</span>
                      {reading && <span className="ml-1.5 font-medium text-fg">{reading}</span>}
                    </span>
                  ) : (
                    badge && <span className="rounded-full bg-accent/10 px-2 text-[0.6875rem] leading-[18px] font-medium text-accent">{badge}</span>
                  )}
                </span>
                <span className="mt-0.5 block text-[0.75rem] leading-[1.45] text-fg-2">{hint}</span>
                {parts}
              </span>
              <Check className={clsx("mt-0.5 size-[18px] shrink-0 text-accent", !on && "invisible")} strokeWidth={2.5} aria-hidden />
            </button>
          );
        })}
        </div>
        {extra && (
          <div className="mt-2 border-t border-line pt-2">
            <button
              type="button"
              role="menuitem"
              tabIndex={-1}
              onClick={() => {
                setOpen(false);
                extra.run();
              }}
              className="flex w-full items-center gap-3 rounded-xl px-2.5 py-2 text-left text-[0.8125rem] font-medium -outline-offset-2 transition-colors hover:bg-fill focus:bg-fill"
            >
              <span aria-hidden className="grid w-9 place-items-center text-fg-2">
                <extra.icon className="size-4" strokeWidth={1.75} />
              </span>
              {extra.label}
            </button>
          </div>
        )}
      </Popover>
    </>
  );
}
