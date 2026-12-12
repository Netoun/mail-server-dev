// @vitest-environment happy-dom
import { cleanup, render, screen } from "@testing-library/preact";
import { afterEach, expect, test, vi } from "vite-plus/test";

import { MailChecks } from "./mail-checks";

vi.mock("./mail-checks.css", () => ({
  checkDetail: "",
  checkItem: "",
  checkLevel: "",
  checkLevelError: "",
  checksList: "",
}));

afterEach(cleanup);

test("lists every check with its level in words, its message and its detail", () => {
  render(
    <MailChecks
      checks={[
        {
          id: "local-link",
          niveau: "error",
          message: "A link is local",
          détail: "http://localhost",
        },
        { id: "date-missing", niveau: "warning", message: "No Date", détail: "" },
      ]}
    />,
  );

  expect(screen.getByText("Error")).toBeTruthy();
  expect(screen.getByText("Warning")).toBeTruthy();
  expect(screen.getByText("A link is local")).toBeTruthy();
  expect(screen.getByText("http://localhost")).toBeTruthy();
  expect(screen.getAllByRole("listitem")).toHaveLength(2);
});

test("says so when nothing was found", () => {
  render(<MailChecks checks={[]} />);

  expect(screen.getByText("No issue found by the static checks.")).toBeTruthy();
});
