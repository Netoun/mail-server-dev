import type { Settings } from "./settings-store";

export function onNewMail(
  mail: { id: number; subject?: string; is_read: boolean },
  settings: Settings,
  open: (path: string) => void,
) {
  if (mail.is_read) return;
  const path = `/mail/${mail.id}`;
  if (settings.notifications && typeof Notification !== "undefined") {
    if (Notification.permission === "granted") {
      const notification = new Notification("📧 New email", {
        body: mail.subject || "You have received a new email",
        icon: "/favicon.svg",
      });
      notification.onclick = () => {
        window.focus();
        open(path);
        notification.close();
      };
    }
  }
  if (settings.openNewMail) open(path);
}
