import { TriangleAlert } from "lucide-react";
import { fromBackend } from "../i18n";

/**
 * Something Netwend couldn't do by itself and the user should look at, as the
 * backend put it. It stays where the thing it is about is shown, calm, until
 * that changes again.
 */
export function Notice({ messages }: { messages: string[] }) {
  if (messages.length === 0) return null;
  return (
    <div role="status" className="flex gap-2.5 rounded-lg bg-warn/8 px-3 py-2.5 text-[0.78125rem] leading-relaxed text-warn">
      <TriangleAlert className="mt-0.5 size-4 shrink-0" aria-hidden />
      <div className="selectable flex min-w-0 flex-col gap-1.5 break-words">
        {messages.map((message) => (
          <p key={message}>{fromBackend(message)}</p>
        ))}
      </div>
    </div>
  );
}
