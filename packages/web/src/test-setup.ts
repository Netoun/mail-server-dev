import { vi } from "vite-plus/test";

// vanilla-extract does not build CSS in the test run, and a *.css.ts shared by several test
// files fails to load in parallel ("No CSS for file"). Class names are irrelevant to the tests.
vi.mock("./lib/ui.css", () => ({
  btnPrimary: "",
  btnOutline: "",
  btnGhost: "",
  btnDanger: "",
  iconBtn: "",
  segmented: "",
  segment: "",
  segmentCount: "",
  pill: "",
  liveDot: "",
  fieldLabel: "",
  mono: "",
  stage: "",
}));
