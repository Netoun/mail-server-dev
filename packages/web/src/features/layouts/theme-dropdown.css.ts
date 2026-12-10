import { style } from "@vanilla-extract/css";
import { vars } from "../../lib/theme.css";

export const themeMenu = style({
  position: "absolute",
  top: `calc(100% + ${vars.space.s2})`,
  right: 0,
  zIndex: 10,
  minWidth: 160,
  padding: vars.space.s1,
  display: "flex",
  flexDirection: "column",
  gap: 2,
  background: vars.color.canvas,
  borderRadius: 10,
  boxShadow: `0 0 0 1px ${vars.color.line}, 0 12px 32px -8px rgb(20 18 26 / 0.18)`,
});

export const themeOption = style({
  display: "flex",
  alignItems: "center",
  gap: vars.space.s2,
  height: 32,
  padding: `0 ${vars.space.s2}`,
  border: 0,
  borderRadius: 6,
  background: "none",
  color: vars.color.ink,
  font: `400 13px/1 ${vars.font.sans}`,
  textAlign: "left",
  cursor: "pointer",
  selectors: {
    "&:hover": { background: vars.color.surface },
    '&[aria-checked="true"]': { fontWeight: 500 },
  },
});

export const themeCheck = style({ marginLeft: "auto", color: vars.color.accent });
