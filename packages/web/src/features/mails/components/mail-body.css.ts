import { style } from "@vanilla-extract/css";
import { vars } from "../../../lib/theme.css";

export const mailFrame = style({
  width: "100%",
  minHeight: 200,
  border: 0,
  borderRadius: 6,
  // Mail HTML is written for a white page, whatever the inbox theme.
  backgroundColor: "#ffffff",
  colorScheme: "light",
});

// A fixed width wider than the panel scrolls sideways instead of being clamped to it.
export const frameScroller = style({
  minWidth: 0,
  overflowX: "auto",
});

export const mailText = style({
  margin: 0,
  fontFamily: "inherit",
  fontSize: 15,
  lineHeight: 1.7,
  whiteSpace: "pre-wrap",
  overflowWrap: "anywhere",
});

export const viewSwitch = style({
  display: "flex",
  gap: 6,
});

export const viewButton = style({
  padding: "0.25rem 0.75rem",
  backgroundColor: "transparent",
  border: `1px solid ${vars.color.border}`,
  borderRadius: 4,
  color: vars.color.foreground,
  cursor: "pointer",
  selectors: {
    '&[aria-pressed="true"]': {
      backgroundColor: vars.color.primary,
      borderColor: vars.color.primary,
      color: vars.color.primaryForeground,
    },
    "&:disabled": {
      cursor: "not-allowed",
      opacity: 0.5,
    },
  },
});

export const widthSelect = style([
  viewButton,
  {
    marginLeft: "auto",
  },
]);
