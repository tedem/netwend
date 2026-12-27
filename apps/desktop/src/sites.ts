// The sites Connection checks beside the wider internet.

import { hostProblem } from "./monitor";

/** The most sites the backend checks. */
export const MOST_SITES = 8;

/** The host name in what was typed or pasted, a whole address included; null when there is none. */
export function siteName(text: string): string | null {
  const typed = text.trim();
  if (!typed.includes(".")) return null;
  try {
    const { hostname } = new URL(typed.includes("://") ? typed : `https://${typed}`);
    return hostname.includes(".") && hostProblem(hostname, []) === null ? hostname : null;
  } catch {
    return null;
  }
}
