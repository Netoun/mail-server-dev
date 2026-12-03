import { style } from "@vanilla-extract/css";
import { vars } from "../../../lib/theme.css";

export const relayMenu = style({
  display: "flex",
  alignItems: "center",
  gap: 6,
});

export const relayButton = style({
  border: "none",
  cursor: "pointer",
  backgroundColor: vars.color.input,
  color: vars.color.secondaryForeground,
  padding: "0.4rem 0.7rem",
  borderRadius: 6,
  selectors: {
    "&:disabled": { cursor: "not-allowed", opacity: 0.5 },
  },
});
