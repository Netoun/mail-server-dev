// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen } from "@testing-library/preact";
import { afterEach, expect, test, vi } from "vite-plus/test";

import { MailBody } from "./mail-body";

// Class names are irrelevant here, and vanilla-extract output is not built in the test run.
vi.mock("./mail-body.css", () => ({
  mailFrame: "",
  mailText: "",
  viewButton: "",
  viewSwitch: "",
}));

afterEach(cleanup);

const frame = () => document.querySelector("iframe");

test("a mail with HTML and text offers both views and switches between them", () => {
  render(<MailBody html="<p>Hello</p>" text="Plain hello" />);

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
  render(<MailBody html="" text="Only text" />);

  expect((screen.getByText("HTML") as HTMLButtonElement).disabled).toBe(true);
  expect(frame()).toBeNull();
  expect(screen.getByText("Only text")).toBeTruthy();
});

test("the Text button is disabled when the mail has no text, and the HTML shows", () => {
  render(<MailBody html="<p>Only html</p>" text="" />);

  expect((screen.getByText("Text") as HTMLButtonElement).disabled).toBe(true);
  expect(frame()).not.toBeNull();
});

test("the Source tab shows the raw message, its size and a Download link", () => {
  render(
    <MailBody
      html="<p>Hi</p>"
      text="Hi"
      source={{ id: 7, text: "Subject: Hi\r\n\r\nHi", size: 2048 }}
    />,
  );

  fireEvent.click(screen.getByText("Source (2.0 KB)"));
  expect(frame()).toBeNull();
  expect(document.querySelector("pre")?.textContent).toBe("Subject: Hi\r\n\r\nHi");
  const link = screen.getByText("Download") as HTMLAnchorElement;
  expect(link.getAttribute("href")).toBe("/api/mails/7/download");
});

test("without a source there is no Source tab", () => {
  render(<MailBody html="<p>Hi</p>" text="Hi" />);
  expect(screen.queryByText(/Source/)).toBeNull();
});
