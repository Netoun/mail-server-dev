import { style } from "@vanilla-extract/css";
import { vars } from "../../../lib/theme.css";

export const attachmentsList = style({
  display: "flex",
  flexWrap: "wrap",
  gap: vars.space.s2,
});

export const attachmentChip = style({
  display: "inline-flex",
  alignItems: "center",
  gap: vars.space.s2,
  maxWidth: "100%",
  height: 36,
  padding: `0 ${vars.space.s1} 0 ${vars.space.s3}`,
  borderRadius: vars.radius,
  background: vars.color.surface,
  color: vars.color.ink,
  fontSize: 13,
  textDecoration: "none",
  transition: "background-color 0.15s ease",
  selectors: { "&:hover": { background: vars.color.surface2 } },
});

export const attachmentName = style({
  minWidth: 0,
  overflow: "hidden",
  textOverflow: "ellipsis",
  whiteSpace: "nowrap",
});

export const attachmentSize = style({
  font: `400 12px ${vars.font.mono}`,
  color: vars.color.ink2,
  whiteSpace: "nowrap",
});

export const attachmentDownload = style({
  display: "grid",
  placeItems: "center",
  width: 28,
  height: 28,
  flex: "none",
  color: vars.color.ink2,
});
