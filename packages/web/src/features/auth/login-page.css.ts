import { keyframes, style } from "@vanilla-extract/css";
import { vars } from "../../lib/theme.css";

export const loginRoot = style({
  display: "grid",
  placeItems: "center",
  minHeight: "100dvh",
  padding: vars.space.s4,
});

const rise = keyframes({
  from: { opacity: 0, transform: "translateY(8px)" },
  to: { opacity: 1, transform: "none" },
});

export const loginCard = style({
  "@media": {
    "(prefers-reduced-motion: no-preference)": {
      animation: `${rise} 0.35s cubic-bezier(0.22, 1, 0.36, 1) both`,
    },
  },
  display: "flex",
  flexDirection: "column",
  gap: vars.space.s3,
  width: "100%",
  maxWidth: 360,
});

export const loginBrand = style({
  display: "inline-flex",
  alignItems: "center",
  gap: 10,
  marginBottom: vars.space.s4,
  font: `500 16px/1 ${vars.font.sans}`,
  letterSpacing: "-0.04em",
});

export const loginSuffix = style({
  font: `400 14px/1 ${vars.font.mono}`,
  letterSpacing: 0,
  color: vars.color.ink2,
});

export const loginTitle = style({
  margin: 0,
  font: `500 24px/1.2 ${vars.font.sans}`,
  letterSpacing: "-0.025em",
});

export const loginHint = style({
  margin: 0,
  color: vars.color.ink2,
  lineHeight: 1.5,
});

export const loginForm = style({
  display: "flex",
  flexDirection: "column",
  gap: vars.space.s4,
  marginTop: vars.space.s3,
});

export const loginField = style({
  display: "flex",
  flexDirection: "column",
  gap: vars.space.s1,
});

export const loginLabel = style({
  font: `500 13px/1.4 ${vars.font.sans}`,
});

export const loginInput = style({
  height: 36,
  padding: `0 ${vars.space.s3}`,
  border: 0,
  borderRadius: vars.radius,
  outline: "none",
  background: vars.color.canvas,
  boxShadow: `0 0 0 1px ${vars.color.lineStrong}`,
  color: vars.color.ink,
  font: `400 14px/1 ${vars.font.sans}`,
  selectors: {
    "&:focus-visible": { boxShadow: `0 0 0 2px ${vars.color.accent}` },
  },
});

export const loginError = style({
  margin: 0,
  color: vars.color.danger,
  fontSize: 13,
});

export const loginSubmit = style({ height: 36, marginTop: vars.space.s2 });
