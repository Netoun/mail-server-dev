import { style } from "@vanilla-extract/css";
import { vars } from "../../../lib/theme.css";

export const headersTable = style({
  width: "100%",
  borderCollapse: "collapse",
  fontSize: 14,
});

export const headerKey = style({
  padding: "0.35rem 0.75rem 0.35rem 0",
  borderBottom: `1px solid ${vars.color.border}`,
  fontWeight: 600,
  textAlign: "left",
  verticalAlign: "top",
  whiteSpace: "nowrap",
});

export const headerValue = style({
  padding: "0.35rem 0",
  borderBottom: `1px solid ${vars.color.border}`,
  overflowWrap: "anywhere",
});
