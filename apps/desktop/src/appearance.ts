import { isTauri } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { setLanguage } from "./i18n";
import type { AppSettings } from "./types";

const dark = () => window.matchMedia("(prefers-color-scheme: dark)").matches;

/** Where the appearance of last time is kept, so the window opens in it before the settings are read. */
export const APPEARANCE_KEY = "netwend.appearance";

/** Applies the theme and language the window had last time. Call before the first render. */
export function applyRemembered() {
  try {
    const kept = JSON.parse(localStorage.getItem(APPEARANCE_KEY) ?? "null") as { theme?: string; language?: string } | null;
    const theme = kept?.theme === "light" || kept?.theme === "dark" ? kept.theme : dark() ? "dark" : "light";
    document.documentElement.dataset.theme = theme;
    if (kept?.language === "tr" || kept?.language === "en") setLanguage(kept.language);
  } catch {
    // Without it the window opens dark and in English, as the page is written.
  }
}

/** Keeps the appearance in effect for the next time the window opens. */
function rememberAppearance(theme: "light" | "dark", language: string) {
  try {
    localStorage.setItem(APPEARANCE_KEY, JSON.stringify({ theme, language }));
  } catch {
    // Not kept; the next start shows the defaults for a moment.
  }
}

/**
 * Applies the chosen appearance to the page and the window, and returns the
 * theme in effect: the system's while "system" is chosen, following it as it
 * changes.
 */
export function useAppearance(settings: AppSettings | null, language: string): "light" | "dark" {
  const [systemDark, setSystemDark] = useState(dark);

  useEffect(() => {
    const query = window.matchMedia("(prefers-color-scheme: dark)");
    const onChange = () => setSystemDark(query.matches);
    query.addEventListener("change", onChange);
    return () => query.removeEventListener("change", onChange);
  }, []);

  // Until the settings are read, the appearance of last time stays.
  const remembered = document.documentElement.dataset.theme === "light" ? "light" : "dark";
  const choice = settings?.theme ?? "system";
  const resolved = !settings ? remembered : choice === "system" ? (systemDark ? "dark" : "light") : choice;

  useEffect(() => {
    const root = document.documentElement;
    root.dataset.theme = resolved;
    root.dataset.grain = settings?.grain ?? "window";
    root.style.setProperty("--grain", String((settings?.grainStrength ?? 20) / 100));
    if (settings) rememberAppearance(resolved, language);
  }, [resolved, settings, language]);

  // The window itself: its title bar buttons and the color behind the page.
  useEffect(() => {
    if (!isTauri() || !settings) return;
    void import("@tauri-apps/api/window").then(({ getCurrentWindow }) => {
      const window = getCurrentWindow();
      void window.setTheme(choice === "system" ? null : choice).catch(() => undefined);
      const background = resolved === "dark" ? "#080B12" : "#F3F5F9";
      void window.setBackgroundColor(background).catch(() => undefined);
    });
  }, [choice, resolved, settings === null]);

  return resolved;
}
