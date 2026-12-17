import { tr } from "./locales/tr";

/** The languages Netwend speaks. English is the source; Turkish is a dictionary over it. */
export type Language = "en" | "tr";

let current: Language = "en";
const missing = new Set<string>();

export function setLanguage(language: Language) {
  current = language;
  document.documentElement.lang = language;
}

export function language(): Language {
  return current;
}

/**
 * The text in the app's language. `text` is the English original, which is
 * also the dictionary's key; `{name}` in it is filled from `vars`. Call it
 * while rendering, never at module level, so a change of language shows.
 */
export function t(text: string, vars?: Record<string, string | number>): string {
  let template = text;
  if (current === "tr") {
    const translated = tr[text];
    if (translated === undefined) missing.add(text);
    else template = translated;
  }
  if (!vars) return template;
  return template.replace(/\{(\w+)\}/g, (whole, key: string) => (key in vars ? String(vars[key]) : whole));
}

// For checking coverage while developing: the English texts shown without a
// Turkish translation since the app started.
if (import.meta.env.DEV) {
  (window as unknown as { untranslated: () => string[] }).untranslated = () => [...missing];
}
