import { create } from "zustand";

export interface Settings {
  notifications: boolean;
  openNewMail: boolean;
}

interface SettingsState extends Settings {
  setNotifications: (enabled: boolean) => Promise<void>;
  setOpenNewMail: (enabled: boolean) => void;
}

const NOTIFICATIONS_KEY = "settings.notifications";
const OPEN_NEW_MAIL_KEY = "settings.openNewMail";

function load(key: string): boolean {
  return typeof window !== "undefined" && localStorage.getItem(key) === "true";
}

function save(key: string, value: boolean) {
  if (typeof window !== "undefined") localStorage.setItem(key, String(value));
}

export const useSettingsStore = create<SettingsState>((set) => ({
  // A stored "on" is only honoured while the browser still grants the permission.
  notifications:
    load(NOTIFICATIONS_KEY) && typeof Notification !== "undefined"
      ? Notification.permission === "granted"
      : false,
  openNewMail: load(OPEN_NEW_MAIL_KEY),
  setNotifications: async (enabled) => {
    if (enabled) {
      if (typeof Notification === "undefined") return;
      const permission =
        Notification.permission === "default"
          ? await Notification.requestPermission()
          : Notification.permission;
      if (permission !== "granted") return;
    }
    set({ notifications: enabled });
    save(NOTIFICATIONS_KEY, enabled);
  },
  setOpenNewMail: (enabled) => {
    set({ openNewMail: enabled });
    save(OPEN_NEW_MAIL_KEY, enabled);
  },
}));
