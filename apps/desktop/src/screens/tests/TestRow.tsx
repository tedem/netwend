import type { LucideIcon } from "lucide-react";
import type { ReactNode } from "react";
import { Button, Mono } from "../../components/ui";

/** One test of a host: what it is, a button that runs it, and what it found. */
export function TestRow({
  icon: Icon,
  title,
  hint,
  ran,
  action,
  children,
}: {
  icon: LucideIcon;
  title: string;
  hint: string;
  /** The host the result under it is about. */
  ran?: string | null;
  action: ReactNode;
  children?: ReactNode;
}) {
  return (
    <div className="px-3 py-3">
      <div className="flex items-start gap-3">
        <Icon className="mt-0.5 size-4 shrink-0 text-fg-3" strokeWidth={1.75} aria-hidden />
        <div className="min-w-0 flex-1">
          <p className="flex items-baseline gap-2 text-[0.8125rem]">
            <span className="shrink-0">{title}</span>
            {ran && <Mono className="truncate text-fg-3">{ran}</Mono>}
          </p>
          <p className="mt-0.5 max-w-[66ch] text-[0.71875rem] leading-relaxed text-fg-3">{hint}</p>
        </div>
        {action}
      </div>
      {children}
    </div>
  );
}

/** The button of a test, the same width in every row. */
export function RunButton({ busy, disabled, label, onClick }: { busy: boolean; disabled: boolean; label: string; onClick(): void }) {
  return (
    <Button busy={busy} disabled={disabled} onClick={onClick} className="min-w-24 shrink-0" aria-label={busy ? label : undefined}>
      {busy ? "" : label}
    </Button>
  );
}
