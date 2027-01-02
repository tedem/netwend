import clsx from "clsx";
import type { ReactNode } from "react";
import { fromBackend, wasDeclined } from "../i18n";

/** Why something didn't work, as the backend put it. A password dialog the user closed is no error. */
export function Failure({ message, className, children }: { message: string; className?: string; children?: ReactNode }) {
  const declined = wasDeclined(message);
  return (
    <p role={declined ? "status" : "alert"} className={clsx("selectable text-[0.75rem]", declined ? "text-fg-2" : "text-bad", className)}>
      {fromBackend(message)}
      {children}
    </p>
  );
}
