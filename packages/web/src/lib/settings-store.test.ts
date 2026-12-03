// @vitest-environment happy-dom
import { beforeEach, expect, test, vi } from "vite-plus/test";

beforeEach(() => {
  localStorage.clear();
  vi.resetModules();
});

function stubNotification(permission: string, result = "granted") {
  const requestPermission = vi.fn(async () => result);
  vi.stubGlobal("Notification", { permission, requestPermission });
  return requestPermission;
}

test("loading the store never asks for notification permission", async () => {
  const request = stubNotification("default");
  await import("./settings-store");
  expect(request).not.toHaveBeenCalled();
});

test("enabling notifications asks permission and persists", async () => {
  const request = stubNotification("default");
  const { useSettingsStore } = await import("./settings-store");
  await useSettingsStore.getState().setNotifications(true);
  expect(request).toHaveBeenCalledTimes(1);
  expect(useSettingsStore.getState().notifications).toBe(true);
  expect(localStorage.getItem("settings.notifications")).toBe("true");
});

test("a denied permission leaves notifications off", async () => {
  stubNotification("default", "denied");
  const { useSettingsStore } = await import("./settings-store");
  await useSettingsStore.getState().setNotifications(true);
  expect(useSettingsStore.getState().notifications).toBe(false);
});

test("settings survive a reload", async () => {
  stubNotification("granted");
  localStorage.setItem("settings.notifications", "true");
  localStorage.setItem("settings.openNewMail", "true");
  const { useSettingsStore } = await import("./settings-store");
  expect(useSettingsStore.getState().notifications).toBe(true);
  expect(useSettingsStore.getState().openNewMail).toBe(true);
});
