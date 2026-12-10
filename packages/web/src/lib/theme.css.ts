import { createTheme, globalStyle } from "@vanilla-extract/css";

// The values live in style.css (light on :root, dark on .dark); this contract names them for
// the *.css.ts files. Spacing is one scale: every gap and padding uses a step of it.
export const [themeClass, vars] = createTheme({
  color: {
    canvas: "var(--canvas)",
    surface: "var(--surface)",
    surface2: "var(--surface-2)",
    ink: "var(--ink)",
    ink2: "var(--ink-2)",
    line: "var(--line)",
    lineStrong: "var(--line-strong)",
    accent: "var(--accent)",
    accentLight: "var(--accent-light)",
    accentWash: "var(--accent-wash)",
    live: "var(--live)",
    danger: "var(--danger)",
    action: "var(--action)",
    actionFg: "var(--action-fg)",
    stage: "var(--stage)",
    stageViolet: "var(--stage-violet)",
  },
  space: {
    s1: "4px",
    s2: "8px",
    s3: "12px",
    s4: "16px",
    s5: "24px",
    s6: "32px",
    s7: "48px",
  },
  font: {
    sans: '"Geist Variable", ui-sans-serif, system-ui, sans-serif',
    mono: '"Geist Mono Variable", ui-monospace, monospace',
  },
  radius: "8px",
});

// The theme class sits on #app, so these rules use the contract only inside it.
globalStyle(`.${themeClass}`, {
  minHeight: "100dvh",
  fontFamily: vars.font.sans,
  fontSize: 14,
  backgroundColor: vars.color.canvas,
  color: vars.color.ink,
  fontFeatureSettings: '"tnum"',
});

globalStyle(`.${themeClass} code, .${themeClass} kbd, .${themeClass} pre`, {
  fontFamily: vars.font.mono,
});
