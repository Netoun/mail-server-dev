import { style } from "@vanilla-extract/css";

export const logoStyles = style({
  display: "flex",
  alignItems: "center",
  gap: 9,
});

export const logoWord = style({
  fontFamily: "'Geist Mono Variable', monospace",
  fontWeight: 500,
  fontSize: "0.95rem",
  letterSpacing: "-0.04em",
  color: "var(--foreground)",
  whiteSpace: "nowrap",
});

export const logoAccent = style({
  color: "var(--brand-accent)",
});
