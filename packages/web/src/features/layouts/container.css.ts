import { style } from "@vanilla-extract/css";
import { vars } from "../../lib/theme.css";

export const containerStyles = style({
  display: "grid",
  gridTemplateColumns: "var(--sidebar-width) minmax(0, 1fr)",
  gridTemplateRows: "var(--header-height) minmax(0, 1fr)",
  gridTemplateAreas: `
    "header header"
    "sidebar main"
  `,
  width: "100vw",
  height: "100dvh",
  vars: {
    "--sidebar-width": "384px",
    "--header-height": "56px",
  },
  "@media": {
    "screen and (max-width: 1024px)": {
      vars: { "--sidebar-width": "320px" },
    },
    "screen and (max-width: 768px)": {
      vars: { "--header-height": "52px" },
      gridTemplateColumns: "minmax(0, 1fr)",
      gridTemplateAreas: `
        "header"
        "main"
      `,
    },
  },
});

export const mainStyles = style({
  gridArea: "main",
  minHeight: 0,
  // The whole pane scrolls, so a long mail is read at full height.
  overflowY: "auto",
  background: vars.color.canvas,
});
