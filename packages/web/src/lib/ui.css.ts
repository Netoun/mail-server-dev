import { style } from "@vanilla-extract/css";
import { vars } from "./theme.css";

/** Shared controls. One button anatomy: 32 px high, 8 px radius, 13 px medium label. */
const btn = style({
  display: "inline-flex",
  alignItems: "center",
  justifyContent: "center",
  flexShrink: 0,
  gap: vars.space.s2,
  height: 32,
  padding: `0 ${vars.space.s3}`,
  borderRadius: vars.radius,
  border: "1px solid transparent",
  background: "none",
  color: "inherit",
  font: `500 13px/1 ${vars.font.sans}`,
  whiteSpace: "nowrap",
  textDecoration: "none",
  cursor: "pointer",
  transition: "background-color 0.15s ease, color 0.15s ease",
  selectors: {
    "&:disabled": { opacity: 0.45, cursor: "not-allowed" },
  },
});

export const btnPrimary = style([
  btn,
  { background: vars.color.action, color: vars.color.actionFg },
]);

export const btnOutline = style([
  btn,
  {
    borderColor: vars.color.lineStrong,
    selectors: { "&:hover:not(:disabled)": { background: vars.color.surface } },
  },
]);

export const btnGhost = style([
  btn,
  {
    padding: `0 ${vars.space.s2}`,
    color: vars.color.ink2,
    selectors: {
      "&:hover:not(:disabled)": { background: vars.color.surface2, color: vars.color.ink },
      '&[aria-pressed="true"]': { color: vars.color.ink, background: vars.color.accentWash },
    },
  },
]);

export const btnDanger = style([
  btn,
  {
    color: vars.color.danger,
    borderColor: `color-mix(in oklab, ${vars.color.danger} 35%, transparent)`,
    selectors: {
      "&:hover:not(:disabled)": {
        background: `color-mix(in oklab, ${vars.color.danger} 8%, transparent)`,
      },
    },
  },
]);

export const iconBtn = style({ width: 32, padding: 0 });

/** Segmented control: the pressed segment is a raised canvas chip. */
export const segmented = style({
  display: "inline-flex",
  padding: 2,
  borderRadius: 10,
  background: vars.color.surface,
});

export const segment = style({
  display: "inline-flex",
  alignItems: "center",
  gap: vars.space.s1,
  height: 28,
  padding: `0 ${vars.space.s3}`,
  border: 0,
  borderRadius: 8,
  background: "none",
  color: vars.color.ink2,
  font: `500 13px/1 ${vars.font.sans}`,
  cursor: "pointer",
  selectors: {
    '&[aria-pressed="true"]': {
      background: vars.color.canvas,
      color: vars.color.ink,
      boxShadow: `0 0 0 1px ${vars.color.line}, 0 1px 2px rgb(20 18 26 / 0.08)`,
    },
    ".dark &[aria-pressed='true']": { background: vars.color.surface2 },
    "&:disabled": { opacity: 0.45, cursor: "not-allowed" },
  },
});

/** A number on a segment that tells something, like the issues the checks found. */
export const segmentCount = style({
  font: `400 12px/1 ${vars.font.mono}`,
  color: vars.color.ink2,
});

export const pill = style({
  display: "inline-flex",
  alignItems: "center",
  gap: vars.space.s2,
  height: 28,
  padding: `0 ${vars.space.s3}`,
  borderRadius: 999,
  background: vars.color.surface,
  color: vars.color.ink2,
  font: `500 13px/1 ${vars.font.sans}`,
  whiteSpace: "nowrap",
});

/** Green while the event stream is connected, grey while it reconnects. */
export const liveDot = style({
  width: 7,
  height: 7,
  borderRadius: "50%",
  background: vars.color.ink2,
  selectors: { '[data-live="true"] > &': { background: vars.color.live } },
});

export const fieldLabel = style({
  fontSize: 12,
  lineHeight: 1.4,
  color: vars.color.ink2,
});

export const mono = style({
  fontFamily: vars.font.mono,
  fontSize: 12,
});

/** The login page's dark showcase: one 110° gradient. */
export const stage = style({
  borderRadius: 12,
  color: "#ffffff",
  background: `linear-gradient(110deg, ${vars.color.stage} 35%, ${vars.color.stageViolet} 72%, ${vars.color.stage} 100%)`,
});
