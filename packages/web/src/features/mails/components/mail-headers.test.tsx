// @vitest-environment happy-dom
import { cleanup, render, screen } from "@testing-library/preact";
import { afterEach, expect, test, vi } from "vite-plus/test";

import { MailHeaders } from "./mail-headers";

// Class names are irrelevant here, and vanilla-extract output is not built in the test run.
vi.mock("./mail-headers.css", () => ({ headerKey: "", headersTable: "", headerValue: "" }));

afterEach(cleanup);

test("shows every header as a key/value row, repeated ones included", () => {
  render(
    <MailHeaders
      headers={[
        { key: "Received", value: "from a.example.com" },
        { key: "Received", value: "from b.example.com" },
        { key: "X-Custom", value: "value" },
      ]}
    />,
  );

  expect(screen.getAllByText("Received")).toHaveLength(2);
  expect(screen.getByText("from a.example.com")).toBeTruthy();
  expect(screen.getByText("from b.example.com")).toBeTruthy();
  expect(screen.getByText("X-Custom").nextElementSibling?.textContent).toBe("value");
});

test("says so when the mail has no stored headers", () => {
  render(<MailHeaders headers={[]} />);

  expect(screen.getByText("No headers stored for this mail.")).toBeTruthy();
});
