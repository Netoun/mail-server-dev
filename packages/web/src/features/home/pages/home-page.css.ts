import { globalStyle, style } from "@vanilla-extract/css";
import { vars } from "../../../lib/theme.css";

export const homePage = style({
  display: "flex",
  minHeight: "100%",
  padding: vars.space.s5,
  "@media": { "screen and (max-width: 768px)": { padding: vars.space.s2 } },
});

export const homeStage = style({
  flex: 1,
  display: "flex",
  flexDirection: "column",
  justifyContent: "center",
  gap: vars.space.s7,
  padding: `${vars.space.s7} 72px`,
  "@media": {
    "screen and (max-width: 1024px)": { padding: vars.space.s6 },
    "screen and (max-width: 768px)": { padding: `${vars.space.s6} ${vars.space.s4}` },
  },
});

export const homeIntro = style({ maxWidth: 760 });

export const homeTitle = style({
  margin: 0,
  font: `500 44px/1.1 ${vars.font.sans}`,
  letterSpacing: "-0.035em",
  "@media": { "screen and (max-width: 768px)": { fontSize: 30 } },
});

globalStyle(`${homeTitle} code`, {
  font: `500 0.9em/1 ${vars.font.mono}`,
  letterSpacing: "-0.02em",
  color: vars.color.accentLight,
  overflowWrap: "anywhere",
});

export const homeLead = style({
  maxWidth: "56ch",
  marginTop: vars.space.s4,
  fontSize: 16,
  lineHeight: 1.6,
  color: "rgb(255 255 255 / 0.72)",
});

export const homeFacts = style({
  display: "flex",
  flexWrap: "wrap",
  gap: `${vars.space.s4} ${vars.space.s7}`,
  margin: `${vars.space.s6} 0 0`,
});

globalStyle(`${homeFacts} dt`, { fontSize: 13, color: "rgb(255 255 255 / 0.6)" });
globalStyle(`${homeFacts} dd`, {
  margin: `${vars.space.s1} 0 0`,
  font: `500 18px ${vars.font.mono}`,
});

export const homeSnippets = style({
  display: "grid",
  gridTemplateColumns: "repeat(auto-fit, minmax(280px, 1fr))",
  gap: vars.space.s4,
});

export const homeSnippet = style({
  minWidth: 0,
  borderRadius: vars.radius,
  background: "rgb(0 0 0 / 0.4)",
  boxShadow: "0 0 0 1px rgb(255 255 255 / 0.08)",
});

export const homeSnippetHead = style({
  display: "flex",
  alignItems: "center",
  justifyContent: "space-between",
  height: 44,
  padding: `0 ${vars.space.s2} 0 ${vars.space.s4}`,
  borderBottom: "1px solid rgb(255 255 255 / 0.08)",
  font: `400 12px ${vars.font.mono}`,
  color: "rgb(255 255 255 / 0.62)",
});

export const homeCopy = style({
  display: "inline-flex",
  alignItems: "center",
  gap: vars.space.s1,
  height: 28,
  padding: `0 ${vars.space.s2}`,
  border: 0,
  borderRadius: 6,
  background: "none",
  color: "rgb(255 255 255 / 0.8)",
  font: `500 12px ${vars.font.sans}`,
  cursor: "pointer",
  selectors: { "&:hover": { background: "rgb(255 255 255 / 0.1)" } },
});

export const homeCode = style({
  margin: 0,
  padding: vars.space.s4,
  overflowX: "auto",
  font: `400 13px/1.7 ${vars.font.mono}`,
  color: "rgb(255 255 255 / 0.88)",
});

export const homeKey = style({ color: "#c9b8ff" });
export const homeValue = style({ color: "#93e6b4" });
export const homeComment = style({ color: "rgb(255 255 255 / 0.5)" });
