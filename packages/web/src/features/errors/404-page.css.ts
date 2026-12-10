import { style } from "@vanilla-extract/css";
import { vars } from "../../lib/theme.css";
import { btnPrimary } from "../../lib/ui.css";

export const notfoundRoot = style({ display: "flex", padding: vars.space.s6 });

export const notfoundContent = style({
  display: "flex",
  flexDirection: "column",
  alignItems: "flex-start",
  gap: vars.space.s4,
});

export const notfoundTitle = style({
  margin: 0,
  font: `500 32px/1.15 ${vars.font.sans}`,
  letterSpacing: "-0.025em",
});

export const notfoundMessage = style({ margin: 0, color: vars.color.ink2 });

export const notfoundHomeBtn = btnPrimary;
