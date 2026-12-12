// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen } from "@testing-library/preact";
import { afterEach, expect, test, vi } from "vite-plus/test";

import { MailBody, rewriteDeviceWidth } from "./mail-body";

// Class names are irrelevant here, and vanilla-extract output is not built in the test run.
vi.mock("./mail-headers.css", () => ({ headerKey: "", headersTable: "", headerValue: "" }));
vi.mock("./mail-checks.css", () => ({
  checkDetail: "",
  checkItem: "",
  checkLevel: "",
  checkLevelError: "",
  checksList: "",
}));
vi.mock("./mail-body.css", () => ({
  frameScroller: "",
  frameStage: "",
  mailFrame: "",
  mailSource: "",
  mailText: "",
  panel: "",
  toolbar: "",
  toolbarSpacer: "",
  widthSelect: "",
}));

afterEach(cleanup);

const frame = () => document.querySelector("iframe");

test("a mail with HTML and text offers both views and switches between them", () => {
  render(<MailBody mailId={7} html="<p>Hello</p>" text="Plain hello" />);

  expect(frame()).not.toBeNull();
  expect((screen.getByText("HTML") as HTMLButtonElement).disabled).toBe(false);
  expect((screen.getByText("Text") as HTMLButtonElement).disabled).toBe(false);

  fireEvent.click(screen.getByText("Text"));
  expect(frame()).toBeNull();
  expect(screen.getByText("Plain hello")).toBeTruthy();

  fireEvent.click(screen.getByText("HTML"));
  expect(frame()).not.toBeNull();
});

test("the HTML button is disabled when the mail has no HTML, and the text shows", () => {
  render(<MailBody mailId={7} html="" text="Only text" />);

  expect((screen.getByText("HTML") as HTMLButtonElement).disabled).toBe(true);
  expect(frame()).toBeNull();
  expect(screen.getByText("Only text")).toBeTruthy();
});

test("the Text button is disabled when the mail has no text, and the HTML shows", () => {
  render(<MailBody mailId={7} html="<p>Only html</p>" text="" />);

  expect((screen.getByText("Text") as HTMLButtonElement).disabled).toBe(true);
  expect(frame()).not.toBeNull();
});

test("the Source view shows the raw message, and the .eml downloads", () => {
  render(
    <MailBody
      mailId={7}
      html="<p>Hi</p>"
      text="Hi"
      source={{ id: 7, text: "Subject: Hi\r\n\r\nHi", size: 2048 }}
    />,
  );

  fireEvent.click(screen.getByRole("button", { name: "Source" }));
  expect(frame()).toBeNull();
  expect(document.querySelector("pre")?.textContent).toBe("Subject: Hi\r\n\r\nHi");
  const link = screen.getByRole("link", { name: "Download .eml" }) as HTMLAnchorElement;
  expect(link.getAttribute("href")).toBe("api/mails/7/download");
});

test("while the source loads, its view says so and the .eml link is already there", () => {
  render(<MailBody mailId={7} html="<p>Hi</p>" text="Hi" />);
  fireEvent.click(screen.getByRole("button", { name: "Source" }));
  expect(screen.getByText("Loading…")).toBeTruthy();
  const link = screen.getByRole("link", { name: "Download .eml" }) as HTMLAnchorElement;
  expect(link.getAttribute("href")).toBe("api/mails/7/download");
});

test("the width selector offers the fixed widths and defaults to 100%", () => {
  render(<MailBody mailId={7} html="<p>Hi</p>" text="Hi" />);

  const select = screen.getByLabelText("Preview width") as HTMLSelectElement;
  expect([...select.options].map((option) => option.value)).toEqual([
    "100%",
    "1440",
    "1024",
    "768",
    "425",
    "375",
    "320",
  ]);
  expect(select.value).toBe("100%");
  expect(frame()?.style.width).toBe("100%");
  expect(frame()?.getAttribute("sandbox")).toBe(
    "allow-same-origin allow-popups allow-popups-to-escape-sandbox",
  );

  fireEvent.change(select, { target: { value: "1440" } });
  expect(frame()?.style.width).toBe("1440px");
  // No max-width clamp: the frame keeps 1440 px and its wrapper scrolls.
  expect(frame()?.style.maxWidth).toBe("");

  fireEvent.change(select, { target: { value: "375" } });
  expect(frame()?.style.width).toBe("375px");
});

test("the width selector is hidden outside the HTML view", () => {
  render(<MailBody mailId={7} html="<p>Hi</p>" text="Hi" />);
  fireEvent.click(screen.getByText("Text"));
  expect(screen.queryByLabelText("Preview width")).toBeNull();
});

test("device-width media queries are rewritten to width", () => {
  expect(
    rewriteDeviceWidth(
      "@media only screen and (max-device-width: 480px) and ( min-device-width : 320px) {} @media (device-width: 1px) {}",
    ),
  ).toBe(
    "@media only screen and (max-width: 480px) and (min-width : 320px) {} @media (width: 1px) {}",
  );
  const viewport = '<meta name="viewport" content="width=device-width">';
  expect(rewriteDeviceWidth(viewport)).toBe(viewport);
});

test("Headers is one more view in the same switch", () => {
  render(
    <MailBody mailId={7} html="<p>Hi</p>" text="Hi" headers={[{ key: "Subject", value: "Hi" }]} />,
  );

  fireEvent.click(screen.getByRole("button", { name: "Headers" }));
  expect(frame()).toBeNull();
  expect(screen.getByText("Subject")).toBeTruthy();
  expect(screen.queryByLabelText("Preview width")).toBeNull();
});

test("the Checks view lists the checks and counts them on its button", () => {
  render(
    <MailBody
      mailId={7}
      html="<p>Hi</p>"
      text="Hi"
      checks={[{ id: "date-missing", niveau: "warning", message: "No Date", détail: "" }]}
    />,
  );

  const button = screen.getByText("Checks").closest("button") as HTMLButtonElement;
  expect(button.textContent).toContain("1");
  fireEvent.click(button);
  expect(screen.getByText("No Date")).toBeTruthy();
  expect(frame()).toBeNull();
});
