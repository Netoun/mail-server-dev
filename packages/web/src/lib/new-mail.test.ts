// @vitest-environment happy-dom
import { afterEach, beforeEach, expect, test, vi } from "vite-plus/test";

import { onNewMail } from "./new-mail";

const mail = { id: 7, subject: "Hello", is_read: false };
let created: { onclick: (() => void) | null }[];

beforeEach(() => {
  created = [];
  class FakeNotification {
    static permission = "granted";
    onclick: (() => void) | null = null;
    constructor() {
      created.push(this);
    }
    close() {}
  }
  vi.stubGlobal("Notification", FakeNotification);
});
afterEach(() => vi.unstubAllGlobals());

test("no notification and no navigation when both settings are off", () => {
  const open = vi.fn();
  onNewMail(mail, { notifications: false, openNewMail: false }, open);
  expect(created).toHaveLength(0);
  expect(open).not.toHaveBeenCalled();
});

test("notification on: one notification, and clicking it opens the mail", () => {
  const open = vi.fn();
  onNewMail(mail, { notifications: true, openNewMail: false }, open);
  expect(created).toHaveLength(1);
  expect(open).not.toHaveBeenCalled();
  created[0].onclick?.();
  expect(open).toHaveBeenCalledWith("/mail/7");
});

test("open new mail on: navigates to the mail", () => {
  const open = vi.fn();
  onNewMail(mail, { notifications: false, openNewMail: true }, open);
  expect(open).toHaveBeenCalledWith("/mail/7");
});
