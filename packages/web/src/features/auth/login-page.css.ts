import { keyframes, style } from "@vanilla-extract/css";
import { vars } from "../../lib/theme.css";

const rise = keyframes({
  from: { opacity: 0, transform: "translateY(8px)" },
  to: { opacity: 1, transform: "none" },
});

export const loginRoot = style({
  display: "grid",
  gridTemplateColumns: "minmax(0, 1fr) minmax(0, 1.1fr)",
  minHeight: "100dvh",
  "@media": { "screen and (max-width: 900px)": { gridTemplateColumns: "minmax(0, 1fr)" } },
});

export const loginMain = style({
  display: "grid",
  placeItems: "center",
  padding: vars.space.s4,
});

/** The dark showcase beside the form: mail arriving, in the home page's stage. */
export const loginShowcase = style({
  display: "flex",
  flexDirection: "column",
  justifyContent: "center",
  gap: vars.space.s6,
  margin: vars.space.s3,
  padding: `${vars.space.s7} 64px`,
  overflow: "hidden",
  "@media": {
    "screen and (max-width: 1200px)": { padding: vars.space.s7 },
    "screen and (max-width: 900px)": { display: "none" },
  },
});

export const showcaseKicker = style({
  display: "inline-flex",
  alignItems: "center",
  gap: vars.space.s2,
  font: `400 12px/1 ${vars.font.mono}`,
  color: "rgb(255 255 255 / 0.6)",
});

export const showcaseTitle = style({
  margin: 0,
  maxWidth: 440,
  font: `500 36px/1.12 ${vars.font.sans}`,
  letterSpacing: "-0.035em",
  textWrap: "balance",
});

export const showcaseAccent = style({ color: vars.color.accentLight });

export const showcaseList = style({
  display: "flex",
  flexDirection: "column",
  gap: vars.space.s2,
  maxWidth: 460,
  margin: 0,
  padding: 0,
  listStyle: "none",
});

export const showcaseMail = style({
  display: "grid",
  gridTemplateColumns: "auto minmax(0, 1fr) auto",
  alignItems: "center",
  columnGap: vars.space.s3,
  rowGap: 2,
  padding: `${vars.space.s3} ${vars.space.s4}`,
  borderRadius: 10,
  background: "rgb(255 255 255 / 0.05)",
  boxShadow: "inset 0 0 0 1px rgb(255 255 255 / 0.08)",
  selectors: {
    "&:first-child": {
      background: "rgb(255 255 255 / 0.09)",
      boxShadow: `inset 0 0 0 1px color-mix(in oklab, ${vars.color.accentLight} 45%, transparent)`,
    },
  },
  "@media": {
    "(prefers-reduced-motion: no-preference)": {
      animation: `${rise} 0.5s cubic-bezier(0.22, 1, 0.36, 1) both`,
    },
  },
});

export const showcaseAvatar = style({
  gridRow: "span 2",
  display: "grid",
  placeItems: "center",
  width: 32,
  height: 32,
  borderRadius: 8,
  background: "rgb(255 255 255 / 0.1)",
  font: `500 13px/1 ${vars.font.sans}`,
});

export const showcaseFrom = style({ font: `500 13px/1.3 ${vars.font.sans}` });

export const showcaseTime = style({
  font: `400 11px/1 ${vars.font.mono}`,
  color: "rgb(255 255 255 / 0.5)",
});

export const showcaseSubject = style({
  gridColumn: "2 / 4",
  overflow: "hidden",
  textOverflow: "ellipsis",
  whiteSpace: "nowrap",
  font: `400 13px/1.3 ${vars.font.sans}`,
  color: "rgb(255 255 255 / 0.65)",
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
