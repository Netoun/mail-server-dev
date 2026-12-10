import { style } from "@vanilla-extract/css";
import { vars } from "../../../lib/theme.css";

export const relayMenu = style({
  display: "flex",
  flexDirection: "column",
  alignItems: "flex-end",
  gap: vars.space.s2,
  "@media": {
    "screen and (max-width: 768px)": { alignItems: "stretch" },
  },
});

export const relayButtons = style({
  display: "flex",
  gap: vars.space.s2,
  "@media": {
    "screen and (max-width: 768px)": {
      display: "grid",
      gridTemplateColumns: "repeat(auto-fit, minmax(0, 1fr))",
    },
  },
});

export const relayNote = style({
  fontSize: 12,
  color: vars.color.ink2,
  selectors: {
    '&[data-ok="false"]': { color: vars.color.danger },
  },
});

export const relayCode = style({
  font: `400 12px ${vars.font.mono}`,
  color: vars.color.ink,
});
