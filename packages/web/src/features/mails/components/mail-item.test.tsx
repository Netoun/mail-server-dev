// @vitest-environment happy-dom
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { cleanup, render, screen } from "@testing-library/preact";
import { afterEach, expect, test, vi } from "vite-plus/test";

import type { MailSummary } from "../../../types/mail.type";
import { MailItem } from "./mail-item";

vi.mock("./mail-item.css", () => ({
  mailStyles: "",
  mailLink: "",
  mailUnread: "",
  mailSender: "",
  mailDate: "",
  mailSubject: "",
  mailTo: "",
  mailToText: "",
  mailAttachments: "",
  mailPreview: "",
  mailFadeOut: "",
}));
vi.mock("preact-iso", () => ({ useLocation: () => ({ url: "/mail/3", route: vi.fn() }) }));

afterEach(cleanup);

const mail = (overrides: Partial<MailSummary> = {}): MailSummary => ({
  id: 3,
  from_address: "noreply@example.com",
  from_name: "Acme",
  to_address: "ada@example.com",
  to_name: "",
  to: [{ address: "ada@example.com", name: "" }],
  cc: [],
  bcc: [],
  subject: "Acme invoice",
  text: "Thanks",
  date: new Date().toISOString(),
  is_read: false,
  attachments: [],
  ...overrides,
});

const renderItem = (m: MailSummary) =>
  render(
    <QueryClientProvider client={new QueryClient()}>
      <MailItem mail={m} />
    </QueryClientProvider>,
  );

test("a row is a link to the mail, marked current when open", () => {
  renderItem(mail());
  const link = screen.getByRole("link");
  expect(link.getAttribute("href")).toBe("/mail/3");
  expect(link.getAttribute("aria-current")).toBe("page");
});

test("a row with attachments shows their count", () => {
  const attachment = {
    id: 1,
    mail_id: 3,
    filename: "a.csv",
    content_type: "text/csv",
    content_disposition: "attachment",
    size_bytes: 57,
    file_url: "/x",
    content_id: null,
  };
  renderItem(mail({ attachments: [attachment, { ...attachment, id: 2 }] }));
  expect(screen.getByLabelText("2 attachments")).toBeTruthy();
});
