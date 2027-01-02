import { TriangleAlert } from "lucide-react";
import type { ReactNode } from "react";
import { fromBackend } from "../i18n";

/**
 * Something Netwend couldn't do by itself and the user should look at, as the
 * backend put it, with what can be done about it beside it. It stays where
 * the thing it is about is shown, calm, until that changes again.
 */
export function Notice({ title, messages, children }: { title?: string; messages: string[]; children?: ReactNode }) {
  if (messages.length === 0) return null;
  return (
    <div role="status" className="flex items-start gap-2.5 rounded-xl bg-warn/8 px-4 py-3 text-[0.8125rem] leading-relaxed text-warn">
      <TriangleAlert className="mt-0.5 size-4 shrink-0" aria-hidden />
      <div className="selectable flex min-w-0 flex-1 flex-col gap-1.5 break-words">
        {title && <p className="font-semibold">{title}</p>}
        {messages.map((message) => (
          <p key={message}>{fromBackend(message)}</p>
        ))}
      </div>
      {children}
    </div>
  );
}
