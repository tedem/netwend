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
 * A message that came from the backend. What Netwend writes itself is
 * in the dictionary; the system's own words, and rarer errors, are shown as
 * they came.
 */
export function fromBackend(message: string): string {
  if (current !== "tr") return message;
  // The window's messages start with a capital letter, the core's own don't.
  const known = tr[message] ?? tr[message.charAt(0).toLowerCase() + message.slice(1)];
  if (known !== undefined) return known;
  // A record that was set aside: The sentence before it is one the dictionary knows.
  const kept = message.indexOf(KEPT_AS);
  if (kept > 0) {
    const path = message.slice(kept + KEPT_AS.length);
    return `${fromBackend(message.slice(0, kept))}. ${fill(tr["The record is kept as {path}"] ?? "The record is kept as {path}", { path })}`;
  }
  // What a bundled client wrote last stays as it is.
  const said = /\. (?:wireproxy|Arti|It) said: /.exec(message);
  if (said) return fromBackend(message.slice(0, said.index)) + message.slice(said.index);
  // Messages with a name or a reason in them: The rest is a sentence the dictionary knows.
  for (const pattern of NAMED) {
    const [before, after] = pattern.split("{name}");
    const start = message.slice(0, before.length);
    const same = start === before || start.charAt(0).toLowerCase() + start.slice(1) === before;
    if (message.length > before.length + after.length && same && message.endsWith(after)) {
      return fill(tr[pattern] ?? pattern, { name: fromBackend(message.slice(before.length, message.length - after.length)) });
    }
  }
  // A known sentence, then the reason.
  const colon = message.indexOf(": ");
  const sentence = colon > 0 ? tr[message.slice(0, colon)] : undefined;
  return sentence === undefined ? message : `${sentence}: ${fromBackend(message.slice(colon + 2))}`;
}

/** Whether the backend's message says that the user closed the system's password dialog. */
export const wasDeclined = (message: string) => message.startsWith("Canceled; ");

/**
 * Where the window tells why a start or stop didn't work: Connection says it
 * itself, for as long as it takes to read. A message that passes is for other
 * screens, and for what the user called off.
 */
export function whereToTell(message: string, onConnection: boolean): { stays: boolean; passes: boolean } {
  const declined = wasDeclined(message);
  return { stays: !declined, passes: declined || !onConnection };
}

/** How a backend message goes on when it names the file an unreadable record was moved to. */
const KEPT_AS = ". The record is kept as ";

/** Backend messages that carry a name, a path, or a reason, with `{name}` where it stands; each is a key of the dictionary. */
export const NAMED = [
  "{name} isn't an app Netwend found on this computer",
  "A profile named {name} already exists",
  "{name} isn't connected, so its DNS servers weren't put back. Connect it, then choose \"Restore\" again",
  "{name} isn't connected and still has the DNS servers that Netwend set. Connect it, then choose \"Restore\" on the \"DNS\" screen first",
  "The DNS servers {name} were for one network only, so Netwend didn't set them for every network. If that network doesn't use them again, enter them in Windows Settings",
  "the DNS servers of {name} didn't change",
  "the proxy settings of {name} didn't change",
  "{name} uses an automatic proxy configuration, which comes before Netwend's proxy. Turn it off in System Settings, under Network, to use this route",
  "{name} uses a proxy with a username and password, which Netwend couldn't put back as it was. To use this route, turn that proxy off in System Settings, under Network; you may have to enter its password again later",
  "changing the proxy settings failed: {name}",
  "changing DNS failed: {name}",
  "clearing caches failed: {name}",
  "removing the profile failed: {name}",
  "can't run PowerShell: {name}",
  "can't open Netwend Tunnel's local proxy: {name}",
  "Your proxy didn't answer: {name}",
  "Your WireGuard server didn't answer: {name}",
  "Netwend Tunnel couldn't reach Cloudflare: {name}",
  "The WARP registration failed: {name}",
  "can't reach the proxy at {name}",
];

// For checking coverage while developing: the English texts shown without a
// Turkish translation since the app started.
if (import.meta.env.DEV && typeof window !== "undefined") {
  (window as unknown as { untranslated: () => string[] }).untranslated = () => [...missing];
}
