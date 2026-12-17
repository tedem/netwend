// The palette for places CSS variables can't reach: canvas drawing, SVG
// attributes and inline styles. Kept in step with the @theme block in
// styles.css.

export const palette = {
  // Neutrals follow the light or dark appearance, so they are the CSS
  // variables themselves; use them in style props, not canvas drawing.
  bg0: "var(--color-bg-0)",
  bg1: "var(--color-bg-1)",
  bg2: "var(--color-bg-2)",
  bg3: "var(--color-bg-3)",
  fg: "var(--color-fg)",
  fg2: "var(--color-fg-2)",
  fg3: "var(--color-fg-3)",
  /** The logo tile's ink, dark in both appearances. */
  ink: "#0d121b",
  /** Iris: the one action that matters on a screen, and Netwend's own colour. */
  accent: "#8b9dff",
  /** Tide: where a route leaves from, paired with iris in the mark. */
  tide: "#5eead4",
  ok: "#4fd98f",
  warn: "#f2c14e",
  bad: "#ff6b80",
} as const;
