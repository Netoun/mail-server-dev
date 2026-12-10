import { style } from "@vanilla-extract/css";
import { vars } from "../../../lib/theme.css";

export const headersTable = style({
  width: "100%",
  borderCollapse: "collapse",
  font: `400 12px/1.6 ${vars.font.mono}`,
});

const cell = {
  padding: `${vars.space.s2} 0`,
  borderBottom: `1px solid ${vars.color.line}`,
  verticalAlign: "top",
} as const;

export const headerKey = style({
  ...cell,
  paddingRight: vars.space.s5,
  fontWeight: 500,
  color: vars.color.ink2,
  textAlign: "left",
  whiteSpace: "nowrap",
});

export const headerValue = style({
  ...cell,
  overflowWrap: "anywhere",
});
