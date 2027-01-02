import { tr } from "./locales/tr";

/** The languages Netwend speaks. English is the source; Turkish is a dictionary over it. */
export type Language = "en" | "tr";

let current: Language = "en";
const missing = new Set<string>();

export function setLanguage(language: Language) {
  current = language;
  if (typeof document !== "undefined") document.documentElement.lang = language;
}

export function language(): Language {
  return current;
}

function fill(template: string, vars?: Record<string, string | number>): string {
  if (!vars) return template;
  return template.replace(/\{(\w+)\}/g, (whole, key: string) => (key in vars ? String(vars[key]) : whole));
}

/**
 * The text in the app's language. `text` is the English original, which is
 * also the dictionary's key; `{name}` in it is filled from `vars`. Call it
 * while rendering, never at module level, so a change of language shows.
 */
export function t(text: string, vars?: Record<string, string | number>): string {
  if (current !== "tr") return fill(text, vars);
  const translated = tr[text];
  if (translated === undefined) {
    if (import.meta.env.DEV) missing.add(text);
    return fill(text, vars);
  }
  return fill(translated, vars);
}

/**
 * Marks a text kept in a table for `t()` to translate where it is shown. It
 * changes nothing; the dictionary test finds the text by it.
 */
export const msg = (text: string) => text;

/**
 * One of two sentences by `count`: `one` for exactly 1, `other` for the rest.
 * Both are keys of their own, and `{count}` is filled in.
 */
export function plural(count: number, one: string, other: string, vars?: Record<string, string | number>): string {
  return t(count === 1 ? one : other, { count, ...vars });
}

/**
 * A message that came from the backend. The short ones Netwend writes itself
 * are in the dictionary; the system's own words, and long messages with names
 * in them, are shown as they came.
 */
export function fromBackend(message: string): string {
  if (current !== "tr") return message;
  const known = tr[message];
  if (known !== undefined) return known;
  // A record that was set aside: The sentence before it is one the dictionary knows.
  const kept = message.indexOf(KEPT_AS);
  if (kept > 0) {
    const path = message.slice(kept + KEPT_AS.length);
    return `${fromBackend(message.slice(0, kept))}. ${fill(tr["The record is kept as {path}"] ?? "The record is kept as {path}", { path })}`;
  }
  // Messages with a name in them: The rest is a sentence the dictionary knows.
  for (const pattern of NAMED) {
    const [before, after] = pattern.split("{name}");
    if (message.length > before.length + after.length && message.startsWith(before) && message.endsWith(after)) {
      return fill(tr[pattern] ?? pattern, { name: message.slice(before.length, message.length - after.length) });
    }
  }
  return message;
}

/** How a backend message goes on when it names the file an unreadable record was moved to. */
const KEPT_AS = ". The record is kept as ";

/** Backend messages that carry a name or a path, with `{name}` where it stands; each is a key of the dictionary. */
export const NAMED = [
  "{name} isn't an app Netwend found on this computer",
  "A profile named {name} already exists",
  "{name} isn't connected, so its DNS servers weren't put back. Connect it, then choose \"Restore\" again",
  "{name} isn't connected and still has the DNS servers that Netwend set. Connect it, then choose \"Restore\" on the \"DNS\" screen first",
  "The DNS servers {name} were for one network only, so Netwend didn't set them for every network. If that network doesn't use them again, enter them in Windows Settings",
];

// For checking coverage while developing: the English texts shown without a
// Turkish translation since the app started.
if (import.meta.env.DEV && typeof window !== "undefined") {
  (window as unknown as { untranslated: () => string[] }).untranslated = () => [...missing];
}
