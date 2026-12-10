import { style } from "@vanilla-extract/css";
import { vars } from "../../lib/theme.css";
import { btnGhost } from "../../lib/ui.css";

export const deleteAllButton = style([
  btnGhost,
  {
    selectors: {
      '&[data-armed="true"], &[data-armed="true"]:hover': {
        background: vars.color.danger,
        color: "#ffffff",
      },
    },
  },
]);
