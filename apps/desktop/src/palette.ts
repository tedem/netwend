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
  /** The one action that matters on a screen, and Netwend's own color. */
  accent: "var(--color-accent)",
  /** The second series in a chart, and the mark's other color. */
  tide: "var(--color-tide)",
  ok: "var(--color-ok)",
  /** The brighter green of a switch that is on, for dots only. */
  on: "var(--color-on)",
  /** Yellow for a line or a dot, where `warn` is for text. */
  caution: "var(--color-caution)",
  warn: "var(--color-warn)",
  bad: "var(--color-bad)",
} as const;
