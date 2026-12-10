import { keyframes, style } from "@vanilla-extract/css";
import { vars } from "../../../lib/theme.css";

export const mailStyles = style({
  position: "relative",
  padding: `0 ${vars.space.s2}`,
});

export const mailLink = style({
  display: "grid",
  gridTemplateColumns: "16px minmax(0, 1fr) auto",
  columnGap: vars.space.s2,
  rowGap: 2,
  padding: `${vars.space.s3} ${vars.space.s3} ${vars.space.s3} ${vars.space.s2}`,
  borderRadius: vars.radius,
  // Every row sits on a light tint, read or not, so the list reads as rows rather than loose text.
  background: `color-mix(in oklab, ${vars.color.surface2} 55%, transparent)`,
  color: vars.color.ink,
  textDecoration: "none",
  outline: "none",
  transition: "background-color 0.15s ease",
  selectors: {
    "&:hover": { background: vars.color.surface2 },
    "&:focus-visible": { boxShadow: `0 0 0 2px ${vars.color.accent}` },
    '[data-new="true"] > &': { background: vars.color.accentWash },
    '[data-active="true"] > &, [data-active="true"] > &:hover': {
      background: vars.color.canvas,
      boxShadow: `0 0 0 1px ${vars.color.line}, 0 1px 3px rgb(20 18 26 / 0.06)`,
    },
  },
});

export const mailUnread = style({
  width: 6,
  height: 6,
  margin: "7px auto 0",
  borderRadius: "50%",
  selectors: {
    '[data-read="false"] &': { background: vars.color.accent },
  },
});

const readText = {
  '[data-read="true"] &': { fontWeight: 400, color: vars.color.ink2 },
};

export const mailSender = style({
  minWidth: 0,
  overflow: "hidden",
  textOverflow: "ellipsis",
  whiteSpace: "nowrap",
  fontWeight: 500,
  selectors: readText,
});

export const mailDate = style({
  font: `400 12px/20px ${vars.font.mono}`,
  color: vars.color.ink2,
  selectors: {
    '[data-new="true"] &': { color: vars.color.accent },
    '.dark [data-new="true"] &': { color: vars.color.accentLight },
  },
});

export const mailSubject = style({
  gridColumn: "2 / 4",
  overflow: "hidden",
  textOverflow: "ellipsis",
  whiteSpace: "nowrap",
  fontWeight: 500,
  selectors: readText,
});

export const mailTo = style({
  gridColumn: "2 / 4",
  display: "flex",
  alignItems: "center",
  gap: vars.space.s2,
  minWidth: 0,
  font: `400 12px/1.5 ${vars.font.mono}`,
  color: vars.color.ink2,
});

export const mailToText = style({
  overflow: "hidden",
  textOverflow: "ellipsis",
  whiteSpace: "nowrap",
});

export const mailPreview = style({
  gridColumn: "2 / 4",
  overflow: "hidden",
  textOverflow: "ellipsis",
  whiteSpace: "nowrap",
  fontSize: 13,
  color: vars.color.ink2,
});

export const mailAttachments = style({
  display: "inline-flex",
  alignItems: "center",
  gap: 2,
  flex: "none",
});

const fadeOut = keyframes({
  from: { opacity: 1, transform: "scale(1)" },
  to: { opacity: 0, transform: "scale(0.97)" },
});

export const mailFadeOut = style({
  animation: `${fadeOut} 0.3s forwards`,
});
