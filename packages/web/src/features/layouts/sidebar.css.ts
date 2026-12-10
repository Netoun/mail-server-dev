import { style } from "@vanilla-extract/css";
import { vars } from "../../lib/theme.css";

export const sidebarStyles = style({
  gridArea: "sidebar",
  minHeight: 0,
  display: "flex",
  flexDirection: "column",
  padding: `${vars.space.s4} ${vars.space.s2} 0`,
  background: vars.color.surface,
  color: vars.color.ink,
  "@media": {
    "screen and (max-width: 768px)": {
      position: "fixed",
      inset: "0 auto 0 0",
      width: "min(384px, 88vw)",
      zIndex: 1001,
      boxShadow: "8px 0 32px rgb(0 0 0 / 0.16)",
      transition: "transform 0.25s cubic-bezier(.16,1,.3,1)",
      transform: "translateX(-100%)",
      selectors: { '&[data-open="true"]': { transform: "none" } },
    },
  },
});

export const sidebarOverlay = style({
  display: "none",
  "@media": {
    "screen and (max-width: 768px)": {
      display: "block",
      position: "fixed",
      inset: 0,
      zIndex: 1000,
      background: "rgb(0 0 0 / 0.35)",
      transition: "opacity 0.2s",
      selectors: {
        '&[data-open="true"]': { opacity: 1 },
        '&[data-open="false"]': { opacity: 0, pointerEvents: "none" },
      },
    },
  },
});

export const sidebarClose = style({
  display: "none",
  "@media": {
    "screen and (max-width: 768px)": { display: "inline-flex", flex: "none" },
  },
});

export const sidebarSearch = style({
  display: "flex",
  alignItems: "center",
  gap: vars.space.s2,
  margin: `0 ${vars.space.s2}`,
  padding: `0 ${vars.space.s3}`,
  height: 36,
  background: vars.color.canvas,
  borderRadius: vars.radius,
  boxShadow: `0 0 0 1px ${vars.color.line}`,
  color: vars.color.ink2,
  selectors: {
    "&:focus-within": { boxShadow: `0 0 0 2px ${vars.color.accent}` },
  },
});

export const sidebarSearchRow = style({
  display: "flex",
  alignItems: "center",
  gap: vars.space.s1,
});

export const sidebarSearchInput = style({
  flex: 1,
  minWidth: 0,
  height: "100%",
  border: 0,
  outline: "none",
  background: "transparent",
  color: vars.color.ink,
  fontSize: 13,
  selectors: { "&::placeholder": { color: vars.color.ink2 } },
});

export const sidebarBar = style({
  display: "flex",
  alignItems: "center",
  gap: vars.space.s1,
  minHeight: 48,
  padding: `0 ${vars.space.s2} 0 ${vars.space.s3}`,
});

export const sidebarCount = style({
  marginRight: "auto",
  fontSize: 13,
  color: vars.color.ink2,
});

export const sidebarContent = style({
  flex: 1,
  minHeight: 0,
  overflowY: "auto",
  paddingBottom: vars.space.s4,
});
