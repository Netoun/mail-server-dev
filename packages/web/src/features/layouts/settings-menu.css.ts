import { style } from "@vanilla-extract/css";

export const settingsItem = style({
  display: "flex",
  alignItems: "center",
  gap: 8,
  padding: "0.25rem 0.5rem",
  cursor: "pointer",
  borderRadius: 4,
  whiteSpace: "nowrap",
  selectors: {
    "&:hover": { background: "var(--sidebar-accent)" },
  },
});
