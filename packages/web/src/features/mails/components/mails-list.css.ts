import { style } from "@vanilla-extract/css";
import { vars } from "../../../lib/theme.css";

export const mailsListStyles = style({
  display: "flex",
  flexDirection: "column",
  gap: vars.space.s1,
});

export const mailsListNote = style({
  padding: `${vars.space.s5} ${vars.space.s4}`,
  color: vars.color.ink2,
});
