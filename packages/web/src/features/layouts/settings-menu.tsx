import { useEffect, useRef, useState } from "preact/hooks";
import { useSettingsStore } from "../../lib/settings-store";
import { themeDropdown, themeDropdownButton } from "./theme-dropdown.css";
import { settingsItem } from "./settings-menu.css";

export function SettingsMenu() {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  const { notifications, openNewMail, setNotifications, setOpenNewMail } = useSettingsStore();

  useEffect(() => {
    function handleClick(e: MouseEvent) {
      if (open && ref.current && !ref.current.contains(e.target as Node)) setOpen(false);
    }
    window.addEventListener("mousedown", handleClick);
    return () => window.removeEventListener("mousedown", handleClick);
  }, [open]);

  return (
    <div ref={ref} style={{ position: "relative" }}>
      <button aria-label="Settings" class={themeDropdownButton} onClick={() => setOpen((o) => !o)}>
        <svg
          width="20"
          height="20"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          strokeWidth="2"
          strokeLinecap="round"
          strokeLinejoin="round"
        >
          <line x1="4" y1="7" x2="20" y2="7" />
          <line x1="4" y1="17" x2="20" y2="17" />
          <circle cx="9" cy="7" r="2" fill="var(--background)" />
          <circle cx="15" cy="17" r="2" fill="var(--background)" />
        </svg>
      </button>
      {open && (
        <div class={themeDropdown}>
          <label class={settingsItem}>
            <input
              type="checkbox"
              checked={notifications}
              onChange={(e) => {
                const input = e.currentTarget;
                setNotifications(input.checked).then(() => {
                  input.checked = useSettingsStore.getState().notifications;
                });
              }}
            />
            Browser notifications
          </label>
          <label class={settingsItem}>
            <input
              type="checkbox"
              checked={openNewMail}
              onChange={(e) => setOpenNewMail(e.currentTarget.checked)}
            />
            Open new mail
          </label>
        </div>
      )}
    </div>
  );
}
