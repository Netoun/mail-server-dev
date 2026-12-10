import { globalStyle, style } from "@vanilla-extract/css";
import { vars } from "../../../lib/theme.css";

export const detailsPage = style({
  display: "flex",
  flexDirection: "column",
  gap: vars.space.s5,
  padding: `${vars.space.s6} ${vars.space.s6} ${vars.space.s7}`,
  "@media": {
    "screen and (max-width: 768px)": { padding: `${vars.space.s5} ${vars.space.s4}` },
  },
});

export const detailsHead = style({
  display: "flex",
  alignItems: "flex-start",
  gap: vars.space.s5,
  "@media": {
    "screen and (max-width: 1024px)": { flexDirection: "column", alignItems: "stretch" },
  },
});

export const detailsSubject = style({
  flex: 1,
  margin: 0,
  font: `500 32px/1.15 ${vars.font.sans}`,
  letterSpacing: "-0.025em",
  overflowWrap: "anywhere",
  "@media": { "screen and (max-width: 768px)": { fontSize: 24 } },
});

export const detailsMeta = style({
  display: "flex",
  flexWrap: "wrap",
  gap: `${vars.space.s4} ${vars.space.s7}`,
  margin: 0,
  "@media": {
    "screen and (max-width: 768px)": {
      display: "grid",
      gridTemplateColumns: "1fr 1fr",
      gap: `${vars.space.s4} ${vars.space.s5}`,
    },
  },
});

globalStyle(`${detailsMeta} dd`, { margin: `${vars.space.s1} 0 0`, overflowWrap: "anywhere" });

export const detailsSub = style({
  marginLeft: vars.space.s2,
  font: `400 12px ${vars.font.mono}`,
  color: vars.color.ink2,
  "@media": {
    "screen and (max-width: 768px)": { display: "block", marginLeft: 0 },
  },
});

export const detailsNote = style({
  padding: vars.space.s6,
  color: vars.color.ink2,
});
