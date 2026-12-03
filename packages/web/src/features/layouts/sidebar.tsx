import {
  sidebarStyles,
  sidebarHeader,
  sidebarHeaderTitle,
  sidebarContent,
  sidebarHeaderUnreadCount,
  sidebarOverlay,
  sidebarClose,
  sidebarSearch,
  sidebarSearchInput,
} from "./sidebar.css";
import { MailsList } from "../mails/components/mails-list";
import { MailList } from "../../types/mail.type";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useMemo, useState } from "preact/hooks";
import { filterMails } from "../../utils/filter-mails";
import { markAllReadButton } from "./delete-all-button.css";
import { DeleteAllButton } from "./delete-all-button";
import { useSidebarStore } from "../../lib/sidebar-store";

export function Sidebar() {
  const queryClient = useQueryClient();
  const { data, isLoading, error } = useQuery<MailList>({
    queryKey: ["mails"],
    queryFn: () => fetch("/api/mails").then((res) => res.json()),
  });

  const deleteAll = useMutation({
    mutationFn: () => fetch("/api/mails", { method: "DELETE" }),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ["mails"] }),
  });

  const markAllRead = useMutation({
    mutationFn: () => fetch("/api/mails/read-all", { method: "PATCH" }),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ["mails"] }),
  });

  const unreadCount = data?.filter((mail) => !mail.is_read).length || 0;

  const [search, setSearch] = useState("");
  const filtered = useMemo(() => (data ? filterMails(data, search) : data), [data, search]);

  const isOpen = useSidebarStore((s) => s.isOpen);
  const closeSidebar = useSidebarStore((s) => s.closeSidebar);

  useEffect(() => {
    // Request permission for system notifications
    if (window.Notification && Notification.permission === "default") {
      Notification.requestPermission();
    }
  }, []);

  useEffect(() => {
    const es = new EventSource("/api/events");
    const refresh = () => queryClient.invalidateQueries({ queryKey: ["mails"] });
    es.addEventListener("mail", (event) => {
      refresh();
      try {
        const mail = JSON.parse(event.data);
        if (mail && mail.is_read === false) {
          // System notification
          if (window.Notification && Notification.permission === "granted") {
            new Notification("📧 New email", {
              body: mail.subject || "You have received a new email",
              icon: "/favicon.svg",
            });
          }
        }
      } catch {}
    });
    es.addEventListener("delete", () => {
      refresh();
      queryClient.invalidateQueries({ queryKey: ["mail"] });
    });
    return () => es.close();
  }, [queryClient]);

  // Update page title with unread email count
  useEffect(() => {
    if (unreadCount > 0) {
      document.title = `(${unreadCount}) mail-server-dev`;
    } else {
      document.title = "mail-server-dev";
    }
  }, [unreadCount]);

  // Overlay mobile
  return (
    <>
      <div class={sidebarOverlay} data-open={isOpen} onClick={closeSidebar} />
      <aside class={sidebarStyles} data-open={isOpen} onClick={(e) => e.stopPropagation()}>
        <div class={sidebarHeader}>
          <h1 class={sidebarHeaderTitle}>
            Inbox {unreadCount > 0 && <span class={sidebarHeaderUnreadCount}>{unreadCount}</span>}
          </h1>
          <button aria-label="Close menu" onClick={closeSidebar} class={sidebarClose}>
            ×
          </button>
        </div>
        {unreadCount > 0 && (
          <button type="button" class={markAllReadButton} onClick={() => markAllRead.mutate()}>
            Mark all as read
          </button>
        )}
        {data && data.length > 0 && <DeleteAllButton onConfirm={() => deleteAll.mutate()} />}
        <div class={sidebarSearch}>
          <input
            type="search"
            class={sidebarSearchInput}
            placeholder="Search..."
            aria-label="Search mails"
            value={search}
            onInput={(e) => setSearch(e.currentTarget.value)}
          />
        </div>
        <div class={sidebarContent}>
          <MailsList
            data={filtered}
            isLoading={isLoading}
            error={error}
            emptyMessage={search.trim() ? "No mail matches your search." : undefined}
          />
        </div>
      </aside>
    </>
  );
}
