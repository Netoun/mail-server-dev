import { style } from "@vanilla-extract/css";
import { vars } from "../../lib/theme.css";

export const headerStyles = style({
  gridArea: "header",
  display: "flex",
  alignItems: "center",
  gap: vars.space.s5,
  padding: `0 ${vars.space.s4} 0 ${vars.space.s5}`,
  borderBottom: `1px solid ${vars.color.line}`,
  background: vars.color.canvas,
  "@media": {
    "screen and (max-width: 768px)": {
      gap: vars.space.s2,
      padding: `0 ${vars.space.s2}`,
    },
  },
});

export const wordmark = style({
  display: "inline-flex",
  alignItems: "center",
  gap: 10,
  color: vars.color.ink,
  textDecoration: "none",
  font: `500 16px/1 ${vars.font.sans}`,
  letterSpacing: "-0.04em",
  whiteSpace: "nowrap",
});

export const wordmarkSuffix = style({
  font: `400 14px/1 ${vars.font.mono}`,
  letterSpacing: 0,
  color: vars.color.ink2,
});

export const statusPort = style({
  font: `400 12px/1 ${vars.font.mono}`,
  color: vars.color.ink,
});

export const statusLabel = style({
  "@media": { "screen and (max-width: 768px)": { display: "none" } },
});

export const headerRight = style({
  marginLeft: "auto",
  display: "flex",
  alignItems: "center",
  gap: vars.space.s1,
});

export const toggleLabel = style({
  "@media": { "screen and (max-width: 1024px)": { display: "none" } },
});

export const version = style({
  padding: `0 ${vars.space.s2}`,
  font: `400 12px/1 ${vars.font.mono}`,
  color: vars.color.ink2,
  "@media": { "screen and (max-width: 768px)": { display: "none" } },
});

export const burger = style({
  display: "none",
  "@media": { "screen and (max-width: 768px)": { display: "inline-flex" } },
});
