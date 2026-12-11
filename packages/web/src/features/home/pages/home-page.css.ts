import { globalStyle, keyframes, style } from "@vanilla-extract/css";
import { vars } from "../../../lib/theme.css";

export const homePage = style({
  maxWidth: 1120,
  padding: `${vars.space.s7} ${vars.space.s7} 64px`,
  "@media": { "screen and (max-width: 768px)": { padding: `${vars.space.s6} ${vars.space.s4}` } },
});

export const homeTitle = style({
  margin: 0,
  font: `500 40px/1.1 ${vars.font.sans}`,
  letterSpacing: "-0.035em",
  "@media": { "screen and (max-width: 768px)": { fontSize: 28 } },
});

globalStyle(`${homeTitle} code`, {
  font: `500 0.9em/1 ${vars.font.mono}`,
  letterSpacing: "-0.02em",
  color: vars.color.accent,
  overflowWrap: "anywhere",
});

globalStyle(`.dark ${homeTitle} code`, { color: vars.color.accentLight });

export const homeLead = style({
  maxWidth: "62ch",
  marginTop: vars.space.s3,
  fontSize: 16,
  lineHeight: 1.6,
  color: vars.color.ink2,
});

export const homeActivity = style({
  marginTop: vars.space.s4,
  fontSize: 14,
  lineHeight: 1.6,
  color: vars.color.ink2,
});

globalStyle(`${homeActivity} a`, {
  color: vars.color.ink,
  fontWeight: 500,
  textDecoration: "underline",
  textDecorationColor: vars.color.lineStrong,
  textUnderlineOffset: 3,
  transition: "text-decoration-color 0.15s ease",
});

globalStyle(`${homeActivity} a:hover`, { textDecorationColor: vars.color.accent });

globalStyle(`${homeActivity} time`, { font: `400 13px ${vars.font.mono}` });

// The code window is dark in both themes, so the snippet colours never change.
export const homeWindow = style({
  minWidth: 0,
  marginTop: vars.space.s5,
  overflow: "hidden",
  borderRadius: 12,
  background: vars.color.stage,
  color: "#ffffff",
  boxShadow: [
    "inset 0 1px 0 rgb(255 255 255 / 0.06)",
    "0 0 0 1px rgb(255 255 255 / 0.06)",
    "0 1px 2px rgb(20 18 26 / 0.12)",
    "0 20px 40px -24px rgb(20 18 26 / 0.5)",
  ].join(", "),
});

export const homeTabs = style({
  display: "flex",
  alignItems: "center",
  gap: 2,
  height: 48,
  padding: `0 ${vars.space.s2}`,
  borderBottom: "1px solid rgb(255 255 255 / 0.08)",
  overflowX: "auto",
});

export const homeTab = style({
  flex: "none",
  height: 30,
  padding: `0 ${vars.space.s3}`,
  border: 0,
  borderRadius: 6,
  background: "none",
  color: "rgb(255 255 255 / 0.62)",
  font: `500 13px/1 ${vars.font.sans}`,
  cursor: "pointer",
  transition: "background-color 0.15s ease, color 0.15s ease",
  "@media": { "screen and (max-width: 640px)": { padding: "0 6px" } },
  selectors: {
    "&:hover": { color: "rgb(255 255 255 / 0.9)" },
    '&[aria-selected="true"]': { background: "rgb(255 255 255 / 0.1)", color: "#ffffff" },
    "&:focus-visible": { outlineColor: vars.color.accentLight, outlineOffset: -2 },
  },
});

export const homeCopy = style({
  flex: "none",
  display: "inline-flex",
  alignItems: "center",
  gap: vars.space.s1,
  height: 30,
  marginLeft: "auto",
  padding: `0 ${vars.space.s2}`,
  border: 0,
  borderRadius: 6,
  background: "none",
  color: "rgb(255 255 255 / 0.8)",
  font: `500 12px ${vars.font.sans}`,
  cursor: "pointer",
  selectors: {
    "&:hover": { background: "rgb(255 255 255 / 0.1)" },
    "&:focus-visible": { outlineColor: vars.color.accentLight, outlineOffset: -2 },
  },
});

/** The options the current snippet depends on, as toggles above it. */
export const homeChips = style({
  display: "flex",
  flexWrap: "wrap",
  alignItems: "center",
  gap: vars.space.s2,
  padding: `${vars.space.s3} ${vars.space.s4}`,
  borderBottom: "1px solid rgb(255 255 255 / 0.08)",
});

export const homeChip = style({
  display: "inline-flex",
  alignItems: "center",
  gap: 6,
  height: 28,
  padding: `0 ${vars.space.s3} 0 10px`,
  border: "1px solid rgb(255 255 255 / 0.14)",
  borderRadius: 999,
  background: "none",
  color: "rgb(255 255 255 / 0.72)",
  font: `500 12px/1 ${vars.font.sans}`,
  cursor: "pointer",
  transition: "background-color 0.15s ease, border-color 0.15s ease, color 0.15s ease",
  selectors: {
    "&:hover": { borderColor: "rgb(255 255 255 / 0.3)", color: "#ffffff" },
    '&[aria-pressed="true"]': {
      borderColor: "rgb(179 154 255 / 0.55)",
      background: "rgb(179 154 255 / 0.16)",
      color: "#ffffff",
    },
    "&:focus-visible": { outlineColor: vars.color.accentLight, outlineOffset: 2 },
  },
});

export const homeWarning = style({
  flexBasis: "100%",
  margin: 0,
  fontSize: 12,
  lineHeight: 1.5,
  color: "#ffb4a6",
});

/** On a phone the four tabs need the room: Copy keeps its icon only. */
export const homeCopyLabel = style({
  "@media": { "screen and (max-width: 640px)": { display: "none" } },
});

export const homeCode = style({
  margin: 0,
  // Ten lines: the longest snippet, so switching tabs never moves the page.
  minHeight: `calc(10 * 13px * 1.7 + 2 * ${vars.space.s5})`,
  padding: vars.space.s5,
  overflowX: "auto",
  font: `400 13px/1.7 ${vars.font.mono}`,
  color: "rgb(255 255 255 / 0.88)",
  selectors: {
    "&:focus-visible": { outlineColor: vars.color.accentLight, outlineOffset: -2 },
  },
});

/** One line of a snippet, full width so a highlight spans the window. */
export const homeLine = style({
  display: "block",
  margin: `0 calc(-1 * ${vars.space.s5})`,
  padding: `0 ${vars.space.s5}`,
});

const lineAdded = keyframes({
  from: { backgroundColor: "rgb(179 154 255 / 0.22)" },
  to: { backgroundColor: "rgb(179 154 255 / 0)" },
});

/** A line an option just added: a violet wash that fades out. */
export const homeLineAdded = style({
  animation: `${lineAdded} 1.6s cubic-bezier(0.16, 1, 0.3, 1)`,
  "@media": { "(prefers-reduced-motion: reduce)": { animation: "none" } },
});

export const homeCmd = style({ color: "#ffffff" });
export const homeKey = style({ color: "#c9b8ff" });
export const homeValue = style({ color: "#93e6b4" });
export const homeComment = style({ color: "rgb(255 255 255 / 0.5)" });
