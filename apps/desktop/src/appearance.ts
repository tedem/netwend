import { isTauri } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import type { AppSettings } from "./types";

const dark = () => window.matchMedia("(prefers-color-scheme: dark)").matches;

/**
 * Applies the chosen appearance to the page and the window, and returns the
 * theme in effect: the system's while "system" is chosen, following it as it
 * changes.
 */
export function useAppearance(settings: AppSettings | null): "light" | "dark" {
  const [systemDark, setSystemDark] = useState(dark);

  useEffect(() => {
    const query = window.matchMedia("(prefers-color-scheme: dark)");
    const onChange = () => setSystemDark(query.matches);
    query.addEventListener("change", onChange);
    return () => query.removeEventListener("change", onChange);
  }, []);

  const choice = settings?.theme ?? "system";
  const resolved = choice === "system" ? (systemDark ? "dark" : "light") : choice;

  useEffect(() => {
    const root = document.documentElement;
    root.dataset.theme = resolved;
    root.dataset.grain = settings?.grain ?? "window";
    root.style.setProperty("--grain", String((settings?.grainStrength ?? 50) / 100));
  }, [resolved, settings?.grain, settings?.grainStrength]);

  // The window itself: its title bar buttons and the colour behind the page.
  useEffect(() => {
    if (!isTauri()) return;
    void import("@tauri-apps/api/window").then(({ getCurrentWindow }) => {
      const window = getCurrentWindow();
      void window.setTheme(choice === "system" ? null : choice).catch(() => undefined);
      const background = resolved === "dark" ? "#080B12" : "#F3F5F9";
      void window.setBackgroundColor(background).catch(() => undefined);
    });
  }, [choice, resolved]);

  return resolved;
}
