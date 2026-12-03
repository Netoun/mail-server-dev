import { expect, test } from "vite-plus/test";

import { Mail } from "../types/mail.type";
import { filterMails } from "./filter-mails";

const mail = (id: number, overrides: Partial<Mail>): Mail => ({
  id,
  from_address: "sender@example.com",
  from_name: "",
  to_address: "rcpt@example.com",
  to_name: "",
  to: [],
  cc: [],
  bcc: [],
  subject: "",
  html: "",
  text: "",
  date: "2026-01-01T00:00:00Z",
  is_read: false,
  attachments: [],
  ...overrides,
});

const mails = [
  mail(1, { subject: "Welcome aboard" }),
  mail(2, { from_name: "Alice Acme", from_address: "alice@acme.test" }),
  mail(3, { to_address: "bob@example.com", to_name: "Bobby" }),
  mail(5, { cc: [{ address: "carol@example.com", name: "Carol" }] }),
  mail(4, { text: "Your invoice is attached" }),
];

const ids = (query: string) => filterMails(mails, query).map((m) => m.id);

test("an empty or blank query keeps every mail", () => {
  expect(ids("")).toEqual([1, 2, 3, 5, 4]);
  expect(ids("   ")).toEqual([1, 2, 3, 5, 4]);
});

test("matches subject, sender, recipient and text, ignoring case", () => {
  expect(ids("WELCOME")).toEqual([1]);
  expect(ids("alice@acme")).toEqual([2]);
  expect(ids("bobby")).toEqual([3]);
  expect(ids("bob@")).toEqual([3]);
  expect(ids("Invoice")).toEqual([4]);
  expect(ids("carol")).toEqual([5]);
});

test("a query matching nothing returns an empty list", () => {
  expect(ids("zzz")).toEqual([]);
});
