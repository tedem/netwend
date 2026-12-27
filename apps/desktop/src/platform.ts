import type { Platform } from "./types";

// Until the backend says which system this is, the window is laid out as on
// macOS: Its title bar spacer keeps the page clear of the window's buttons.
let current: Platform = "macos";

/** Set from the snapshot while rendering, so everything below reads the same. */
export function setPlatform(platform: Platform) {
  current = platform;
}

export function platform(): Platform {
  return current;
}

/** A keyboard shortcut as this system writes it: "⌘1" on macOS, "Ctrl+1" elsewhere. */
export function shortcut(key: string): string {
  return current === "macos" ? `⌘${key}` : `Ctrl+${key}`;
}

/** The same shortcut for `aria-keyshortcuts`. */
export function ariaShortcut(key: string): string {
  return `${current === "macos" ? "Meta" : "Control"}+${key}`;
}
