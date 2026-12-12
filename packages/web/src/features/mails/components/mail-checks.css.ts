import { style } from "@vanilla-extract/css";
import { vars } from "../../../lib/theme.css";

export const checksList = style({
  margin: 0,
  padding: 0,
  listStyle: "none",
  display: "grid",
  gap: vars.space.s3,
});

export const checkItem = style({
  display: "grid",
  gap: vars.space.s1,
  paddingBottom: vars.space.s3,
  borderBottom: `1px solid ${vars.color.line}`,
});

// The level is spelled out, so colour never carries it alone; both colours are theme tokens
// already used for text on the panel surface.
export const checkLevel = style({
  font: `600 12px/1.4 ${vars.font.mono}`,
  textTransform: "uppercase",
  color: vars.color.ink2,
});

export const checkLevelError = style({ color: vars.color.danger });

export const checkDetail = style({
  margin: 0,
  font: `400 12px/1.6 ${vars.font.mono}`,
  color: vars.color.ink2,
  whiteSpace: "pre-wrap",
  overflowWrap: "anywhere",
});
