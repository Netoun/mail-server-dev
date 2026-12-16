// @vitest-environment happy-dom
import { act, cleanup, fireEvent, render, screen } from "@testing-library/preact";
import { afterEach, expect, test, vi } from "vite-plus/test";

import { MailBody, rewriteColorScheme, rewriteDeviceWidth } from "./mail-body";
import { usePreviewStore } from "../../../lib/preview-store";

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

afterEach(() => {
  cleanup();
  // The preview options are kept in a module-level store: give every test a fresh one.
  usePreviewStore.setState({ width: "100%", dark: false });
});

// The newest frame: while a mail loads, the previous one is still on screen before it.
const frame = () => [...document.querySelectorAll("iframe")].at(-1) ?? null;
const shownMail = () =>
  document.querySelector('iframe:not([data-loading="true"])')?.getAttribute("srcdoc");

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

test("the previous mail stays on screen until the next one has loaded", () => {
  const { rerender } = render(<MailBody mailId={7} html="<p>First</p>" text="" />);
  fireEvent.load(frame()!);
  const first = frame();

  rerender(<MailBody mailId={8} html="<p>Second</p>" text="" />);
  expect(shownMail()).toContain("First");
  expect(document.querySelector("iframe")).toBe(first);

  fireEvent.load(frame()!);
  expect(shownMail()).toContain("Second");
  expect(document.querySelectorAll("iframe")).toHaveLength(1);
});

test("coming back to the HTML view never shows the mail that was there before", () => {
  const { rerender } = render(<MailBody mailId={7} html="<p>First</p>" text="First" />);
  fireEvent.load(frame()!);
  fireEvent.click(screen.getByText("Text"));
  rerender(<MailBody mailId={8} html="<p>Second</p>" text="Second" />);

  fireEvent.click(screen.getByText("HTML"));
  expect(shownMail()).toBeUndefined();
  fireEvent.load(frame()!);
  expect(shownMail()).toContain("Second");
});

test("a mail whose images never load still shows", () => {
  vi.useFakeTimers();
  try {
    render(<MailBody mailId={7} html="<p>Slow</p>" text="" />);
    expect(shownMail()).toBeUndefined();
    act(() => {
      vi.advanceTimersByTime(300);
    });
    expect(shownMail()).toContain("Slow");
  } finally {
    vi.useRealTimers();
  }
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

test("dark mode forces the mail's prefers-color-scheme rules on, and its light rules off", () => {
  expect(
    rewriteColorScheme(
      "@media (prefers-color-scheme: dark) {} @media screen and (prefers-color-scheme: light) {}",
      true,
    ),
  ).toBe("@media (min-width: 0px) {} @media screen and (max-width: 0px) {}");
  // Spaces and case are tolerated, as some senders write them.
  expect(rewriteColorScheme("@media ( Prefers-Color-Scheme :dark ) {}", true)).toBe(
    "@media (min-width: 0px) {}",
  );
  const html = "<p>No scheme here</p>";
  expect(rewriteColorScheme(html, false)).toBe(html);
  expect(rewriteColorScheme(html, true)).toBe(html);
});

test("the dark toggle rewrites the srcdoc of a mail with dark rules", () => {
  const html = "<style>@media (prefers-color-scheme: dark) { body { background: #000 } }</style>";
  render(<MailBody mailId={7} html={html} text="Hi" />);

  const toggle = screen.getByRole("button", { name: "prefers-color-scheme: dark" });
  expect(toggle.getAttribute("aria-pressed")).toBe("false");
  const light = frame()?.getAttribute("srcdoc");
  expect(light).toContain("(prefers-color-scheme: dark)");

  fireEvent.click(toggle);

  expect(toggle.getAttribute("aria-pressed")).toBe("true");
  const dark = frame()?.getAttribute("srcdoc");
  expect(dark).not.toBe(light);
  expect(dark).toContain("(min-width: 0px)");
  expect(dark).not.toContain("(prefers-color-scheme: dark)");
});

test("the dark toggle leaves a mail without dark rules identical", () => {
  render(<MailBody mailId={7} html="<p>Bright</p>" text="Bright" />);

  const before = frame()?.getAttribute("srcdoc");
  fireEvent.click(screen.getByRole("button", { name: "prefers-color-scheme: dark" }));

  expect(frame()?.getAttribute("srcdoc")).toBe(before);
});

test("the frame never allows scripts, in light or dark mode", () => {
  render(<MailBody mailId={7} html="<p>Hi</p>" text="Hi" />);
  expect(frame()?.getAttribute("sandbox")).not.toContain("allow-scripts");

  fireEvent.click(screen.getByRole("button", { name: "prefers-color-scheme: dark" }));
  expect(frame()?.getAttribute("sandbox")).not.toContain("allow-scripts");
});

test("the dark choice is kept when another mail renders", () => {
  const { rerender } = render(<MailBody mailId={7} html="<p>First</p>" text="First" />);
  fireEvent.click(screen.getByRole("button", { name: "prefers-color-scheme: dark" }));

  rerender(<MailBody mailId={7} html="<p>Second</p>" text="Second" />);

  expect(
    screen.getByRole("button", { name: "prefers-color-scheme: dark" }).getAttribute("aria-pressed"),
  ).toBe("true");
});

test("the dark choice survives the page unmounting while the next mail loads", () => {
  render(<MailBody mailId={7} html="<p>First</p>" text="First" />);
  fireEvent.click(screen.getByRole("button", { name: "prefers-color-scheme: dark" }));
  cleanup();

  render(<MailBody mailId={7} html="<p>Second</p>" text="Second" />);

  expect(
    screen.getByRole("button", { name: "prefers-color-scheme: dark" }).getAttribute("aria-pressed"),
  ).toBe("true");
});

test("the width choice survives the page unmounting while the next mail loads", () => {
  render(<MailBody mailId={7} html="<p>First</p>" text="First" />);
  fireEvent.change(screen.getByLabelText("Preview width"), { target: { value: "375" } });
  cleanup();

  render(<MailBody mailId={7} html="<p>Second</p>" text="Second" />);

  expect(frame()?.style.width).toBe("375px");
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
