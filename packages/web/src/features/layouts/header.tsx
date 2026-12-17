import { useQuery } from "@tanstack/react-query";
import { useThemeStore } from "../../lib/theme-store";
import { useSettingsStore } from "../../lib/settings-store";
import { useSidebarStore } from "../../lib/sidebar-store";
import { useLiveStore } from "../../lib/live-store";
import { basePath } from "../../lib/base-path";
import { BellIcon, Mark, MenuIcon, OpenIcon, SignOutIcon } from "../../lib/icons";
import { btnGhost, iconBtn, liveDot, pill } from "../../lib/ui.css";
import type { ServerConfig } from "../home/pages/home-page";
import { ThemeDropdown } from "./theme-dropdown";
import {
  burger,
  headerRight,
  headerStyles,
  statusLabel,
  statusPort,
  toggleLabel,
  version,
  wordmark,
  wordmarkSuffix,
} from "./header.css";
import { apiFetch, authQueryKey, queryClient, useAuth } from "../../lib/api";

async function signOut() {
  await fetch("api/logout", { method: "POST" });
  // The login page replaces the inbox first, then the mail it had loaded leaves the cache.
  await queryClient.invalidateQueries({ queryKey: authQueryKey });
  queryClient.removeQueries({ predicate: (query) => query.queryKey[0] !== authQueryKey[0] });
}

export function Header() {
  const { data: auth } = useAuth();
  const { theme, setTheme, resolvedTheme } = useThemeStore();
  const { notifications, openNewMail, setNotifications, setOpenNewMail } = useSettingsStore();
  const toggleSidebar = useSidebarStore((s) => s.toggleSidebar);
  const live = useLiveStore((s) => s.live);
  const { data: config } = useQuery<ServerConfig>({
    queryKey: ["config"],
    queryFn: () => apiFetch("api/config").then((res) => res.json()),
  });

  return (
    <header class={headerStyles}>
      <button
        type="button"
        aria-label="Open inbox"
        onClick={toggleSidebar}
        class={`${btnGhost} ${iconBtn} ${burger}`}
      >
        <MenuIcon />
      </button>
      <a class={wordmark} href={`${basePath}/`}>
        <Mark />
        <span>
          mail-server<span class={wordmarkSuffix}>-dev</span>
        </span>
      </a>
      {config && (
        <span
          class={pill}
          data-live={live}
          role="status"
          title={
            live
              ? `SMTP server listening on port ${config.smtpPort}`
              : "Connection to the server lost, reconnecting: new mail shows up once it is back"
          }
        >
          <i class={liveDot} />
          {live ? (
            <>
              <span class={statusLabel}>Listening on</span>
              <span class={statusPort}>:{config.smtpPort}</span>
            </>
          ) : (
            <span>Offline</span>
          )}
        </span>
      )}
      <div class={headerRight}>
        <button
          type="button"
          class={btnGhost}
          aria-pressed={notifications}
          title="Show a browser notification for each new mail"
          onClick={() => void setNotifications(!notifications)}
        >
          <BellIcon />
          <span class={toggleLabel}>Notify</span>
        </button>
        <button
          type="button"
          class={btnGhost}
          aria-pressed={openNewMail}
          title="Open the latest mail on load, then each new mail as it arrives"
          onClick={() => setOpenNewMail(!openNewMail)}
        >
          <OpenIcon />
          <span class={toggleLabel}>Auto-open</span>
        </button>
        <ThemeDropdown theme={theme} setTheme={setTheme} resolvedTheme={resolvedTheme} />
        {auth?.mode === "session" && (
          <button
            type="button"
            class={`${btnGhost} ${iconBtn}`}
            aria-label="Sign out"
            title="Sign out"
            onClick={() => void signOut()}
          >
            <SignOutIcon />
          </button>
        )}
        {config && <span class={version}>v{config.version}</span>}
      </div>
    </header>
  );
}
