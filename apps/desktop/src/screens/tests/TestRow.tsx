import type { ReactNode } from "react";
import { Button, Mono } from "../../components/ui";

/** One test of a host: what it is, a button that runs it, and what it found. */
export function TestRow({
  title,
  hint,
  ran,
  action,
  children,
}: {
  title: string;
  hint: string;
  /** The host the result under it is about. */
  ran?: string | null;
  action: ReactNode;
  children?: ReactNode;
}) {
  return (
    <div className="px-5 py-4">
      <div className="flex items-start gap-3">
        <div className="min-w-0 flex-1">
          <p className="flex items-baseline gap-2 text-[0.875rem]">
            <span className="shrink-0 font-medium">{title}</span>
            {ran && <Mono className="truncate text-fg-3">{ran}</Mono>}
          </p>
          <p className="mt-0.5 max-w-[66ch] text-[0.75rem] leading-relaxed text-fg-3">{hint}</p>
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
