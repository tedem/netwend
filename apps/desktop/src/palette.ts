// The palette for places class names can't reach: SVG and inline styles.
// Every color is the CSS variable itself, so it follows the light or dark
// appearance; use them in style props, never in SVG presentation attributes
// or canvas drawing, which can't read variables.

export const palette = {
  bg0: "var(--color-bg-0)",
  bg1: "var(--color-bg-1)",
  bg2: "var(--color-bg-2)",
  bg3: "var(--color-bg-3)",
  fg: "var(--color-fg)",
  fg2: "var(--color-fg-2)",
  fg3: "var(--color-fg-3)",
  /** Iris: the one action that matters on a screen, and Netwend's own color. */
  accent: "var(--color-accent)",
  /** Tide: where a route leaves from, paired with iris in the mark. */
  tide: "var(--color-tide)",
  ok: "var(--color-ok)",
  warn: "var(--color-warn)",
  bad: "var(--color-bad)",
} as const;

/** `color` at `percent` opacity; works with the variables above. */
export function alpha(color: string, percent: number): string {
  return `color-mix(in srgb, ${color} ${percent}%, transparent)`;
}

/**
 * The dark appearance's colors as plain values, for the logo and the canvas
 * on Connection's panel. Both stay dark in either appearance. Kept in step
 * with the @theme block in styles.css.
 */
export const darkPalette = {
  ink: "#0d121b",
  accent: "#8b9dff",
  tide: "#5eead4",
  ok: "#4fd98f",
  warn: "#f2c14e",
  bad: "#ff6b80",
} as const;
