import {
  sidebarStyles,
  sidebarBar,
  sidebarContent,
  sidebarCount,
  sidebarOverlay,
  sidebarClose,
  sidebarSearch,
  sidebarSearchInput,
  sidebarSearchRow,
} from "./sidebar.css";
import { btnGhost, iconBtn } from "../../lib/ui.css";
import { CloseIcon, SearchIcon } from "../../lib/icons";
import { MailsList } from "../mails/components/mails-list";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useLayoutEffect, useMemo, useRef } from "preact/hooks";
import { filterMails } from "../../utils/filter-mails";
import { DeleteAllButton } from "./delete-all-button";
import { useLocation } from "preact-iso";
import { onNewMail } from "../../lib/new-mail";
import { useSettingsStore } from "../../lib/settings-store";
import { useSidebarStore } from "../../lib/sidebar-store";
import { useLiveStore } from "../../lib/live-store";
import { apiFetch, authQueryKey, mailsQuery } from "../../lib/api";
import { basePath } from "../../lib/base-path";

const homePath = basePath || "/";

export function Sidebar() {
  const queryClient = useQueryClient();
  const location = useLocation();
  const locationRef = useRef(location);
  locationRef.current = location;
  const { data, isLoading, error } = useQuery(mailsQuery);

  const deleteAll = useMutation({
    mutationFn: () => apiFetch("api/mails", { method: "DELETE" }),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ["mails"] }),
  });

  const markAllRead = useMutation({
    mutationFn: () => apiFetch("api/mails/read-all", { method: "PATCH" }),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ["mails"] }),
  });

  const unreadCount = data?.filter((mail) => !mail.is_read).length || 0;

  const search = useSidebarStore((s) => s.search);
  const setSearch = useSidebarStore((s) => s.setSearch);
  const filtered = useMemo(() => (data ? filterMails(data, search) : data), [data, search]);

  const isOpen = useSidebarStore((s) => s.isOpen);
  const closeSidebar = useSidebarStore((s) => s.closeSidebar);

  useEffect(() => {
    const refresh = () => queryClient.invalidateQueries({ queryKey: ["mails"] });
    const connect = () => {
      const es = new EventSource("api/events");
      es.addEventListener("mail", (event) => {
        refresh();
        try {
          const mail = JSON.parse(event.data);
          if (mail)
            onNewMail(mail, useSettingsStore.getState(), (path) => locationRef.current.route(path));
        } catch {}
      });
      es.addEventListener("delete", () => {
        refresh();
        queryClient.invalidateQueries({ queryKey: ["mail"] });
      });
      // After a lost connection (server restart), reload the list: mail may have come in meanwhile.
      es.addEventListener("open", () => {
        if (!useLiveStore.getState().live) refresh();
        useLiveStore.setState({ live: true });
      });
      // A 401 closes the stream for good (session ended): re-check whether to show the login page.
      es.addEventListener("error", () => {
        useLiveStore.setState({ live: false });
        if (es.readyState === EventSource.CLOSED)
          void queryClient.invalidateQueries({ queryKey: authQueryKey });
      });
      return es;
    };
    let es = connect();
    // A page left by a full navigation can stay in the browser's back/forward cache with its stream
    // open. Browsers allow 6 connections per host over HTTP/1.1, so a few of them block every request.
    const onPageHide = () => {
      es.close();
      useLiveStore.setState({ live: false });
    };
    const onPageShow = (event: PageTransitionEvent) => {
      if (event.persisted) es = connect();
    };
    window.addEventListener("pagehide", onPageHide);
    window.addEventListener("pageshow", onPageShow);
    return () => {
      window.removeEventListener("pagehide", onPageHide);
      window.removeEventListener("pageshow", onPageShow);
      es.close();
    };
  }, [queryClient]);

  // Auto-open also applies on arrival: the app loaded on the home page opens the latest mail. Only
  // then, so that the logo still leads to the home page. A layout effect: the home page is replaced
  // before it is painted.
  const arriving = useRef(location.path === homePath);
  useLayoutEffect(() => {
    if (!data || !arriving.current) return;
    arriving.current = false;
    const { path, route } = locationRef.current;
    if (useSettingsStore.getState().openNewMail && data.length > 0 && path === homePath)
      route(`${basePath}/mail/${data[0].id}`, true);
  }, [data]);

  // Update page title with unread email count
  useEffect(() => {
    if (unreadCount > 0) {
      document.title = `(${unreadCount}) mail-server-dev`;
    } else {
      document.title = "mail-server-dev";
    }
  }, [unreadCount]);

  const total = data?.length ?? 0;

  return (
    <>
      <div class={sidebarOverlay} data-open={isOpen} onClick={closeSidebar} />
      <aside class={sidebarStyles} data-open={isOpen} aria-label="Inbox">
        <div class={sidebarSearchRow}>
          <label class={sidebarSearch} style={{ flex: 1 }}>
            <SearchIcon />
            <input
              type="search"
              class={sidebarSearchInput}
              placeholder="Search subject, sender, recipient"
              aria-label="Search mails"
              value={search}
              onInput={(e) => setSearch(e.currentTarget.value)}
            />
          </label>
          <button
            type="button"
            aria-label="Close inbox"
            onClick={closeSidebar}
            class={`${btnGhost} ${iconBtn} ${sidebarClose}`}
          >
            <CloseIcon />
          </button>
        </div>
        {total > 0 && (
          <div class={sidebarBar}>
            <span class={sidebarCount}>
              {total} {total === 1 ? "mail" : "mails"}
              {unreadCount > 0 && `, ${unreadCount} unread`}
            </span>
            {unreadCount > 0 && (
              <button type="button" class={btnGhost} onClick={() => markAllRead.mutate()}>
                Mark all read
              </button>
            )}
            <DeleteAllButton onConfirm={() => deleteAll.mutate()} />
          </div>
        )}
        <nav class={sidebarContent} aria-label="Mails">
          <MailsList
            data={filtered}
            isLoading={isLoading}
            error={error}
            emptyMessage={search.trim() ? "No mail matches your search." : undefined}
          />
        </nav>
      </aside>
    </>
  );
}
