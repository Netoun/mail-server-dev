import { style } from "@vanilla-extract/css";
import { vars } from "../../../lib/theme.css";

export const toolbar = style({
  display: "flex",
  flexWrap: "wrap",
  alignItems: "center",
  gap: vars.space.s2,
});

export const toolbarSpacer = style({ flex: 1 });

export const widthSelect = style({
  appearance: "auto",
  paddingRight: vars.space.s2,
  "@media": { "screen and (max-width: 768px)": { display: "none" } },
});

/** A flat dark field around the mail, so a white mail shows its edges in both themes. */
export const frameStage = style({
  padding: vars.space.s6,
  borderRadius: 12,
  background: vars.color.stage,
  "@media": { "screen and (max-width: 768px)": { padding: vars.space.s2 } },
});

// A fixed width wider than the stage scrolls sideways instead of being clamped to it.
export const frameScroller = style({
  position: "relative",
  minWidth: 0,
  overflowX: "auto",
  display: "flex",
  justifyContent: "safe center",
});

export const mailFrame = style({
  display: "block",
  flex: "none",
  minHeight: 120,
  border: 0,
  borderRadius: vars.radius,
  // Mail HTML is written for a white page, whatever the inbox theme.
  backgroundColor: "#ffffff",
  colorScheme: "light",
  boxShadow: "0 1px 3px rgb(0 0 0 / 0.4)",
  selectors: {
    // Laid out at its real width, so its height is right when it shows.
    '&[data-loading="true"]': { position: "absolute", visibility: "hidden" },
  },
});

export const panel = style({
  margin: 0,
  padding: vars.space.s5,
  borderRadius: 12,
  background: vars.color.surface,
});

export const mailText = style({
  fontFamily: "inherit",
  fontSize: 14,
  lineHeight: 1.7,
  whiteSpace: "pre-wrap",
  overflowWrap: "anywhere",
});

export const mailSource = style({
  font: `400 12px/1.7 ${vars.font.mono}`,
});
