import { style } from "@vanilla-extract/css";

export const mailFrame = style({
  width: "100%",
  minHeight: 200,
  border: 0,
  borderRadius: 6,
  // Mail HTML is written for a white page, whatever the inbox theme.
  backgroundColor: "#ffffff",
  colorScheme: "light",
});

export const mailText = style({
  margin: 0,
  fontFamily: "inherit",
  fontSize: 15,
  lineHeight: 1.7,
  whiteSpace: "pre-wrap",
  overflowWrap: "anywhere",
});
