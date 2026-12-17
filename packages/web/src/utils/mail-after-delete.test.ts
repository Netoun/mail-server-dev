import { expect, test } from "vite-plus/test";

import type { MailList } from "../types/mail.type";
import { mailAfterDelete } from "./mail-after-delete";

const mails = [{ id: 3 }, { id: 2 }, { id: 1 }] as MailList;

test("opens the mail below the deleted one", () => {
  expect(mailAfterDelete(mails, 3)).toBe(2);
  expect(mailAfterDelete(mails, 2)).toBe(1);
});

test("opens the mail above when the last one is deleted", () => {
  expect(mailAfterDelete(mails, 1)).toBe(2);
});

test("opens the first listed mail when the deleted one is hidden by the search", () => {
  expect(mailAfterDelete(mails, 9)).toBe(3);
});

test("opens nothing when no other mail is left", () => {
  expect(mailAfterDelete([{ id: 1 }] as MailList, 1)).toBeUndefined();
  expect(mailAfterDelete([], 1)).toBeUndefined();
});
