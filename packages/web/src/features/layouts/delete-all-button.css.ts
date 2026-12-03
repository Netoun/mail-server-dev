import { style } from "@vanilla-extract/css";
import { vars } from "../../lib/theme.css";

export const deleteAllButton = style({
  width: "100%",
  padding: "0.5rem 1.25rem",
  backgroundColor: "transparent",
  color: vars.color.mutedForeground,
  border: 0,
  borderBottom: `1px solid ${vars.color.border}`,
  textAlign: "left",
  fontSize: 14,
  cursor: "pointer",
  selectors: {
    '&[data-armed="true"]': {
      backgroundColor: vars.color.destructive,
      color: "#ffffff",
    },
  },
});

export const markAllReadButton = style([
  deleteAllButton,
  {
    selectors: {
      "&:hover": { color: vars.color.foreground },
    },
  },
]);
