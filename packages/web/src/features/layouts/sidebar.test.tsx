// @vitest-environment happy-dom
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { cleanup, fireEvent, render, screen } from "@testing-library/preact";
import { afterEach, beforeEach, expect, test, vi } from "vite-plus/test";

import { useSettingsStore } from "../../lib/settings-store";
import { Sidebar } from "./sidebar";

const nav = vi.hoisted(() => ({ path: "/", route: vi.fn() }));

vi.mock("./sidebar.css", () => ({
  sidebarStyles: "",
  sidebarBar: "",
  sidebarContent: "",
  sidebarCount: "",
  sidebarOverlay: "",
  sidebarClose: "",
  sidebarSearch: "",
  sidebarSearchInput: "",
  sidebarSearchRow: "",
}));
vi.mock("./delete-all-button.css", () => ({ deleteAllButton: "" }));
vi.mock("preact-iso", () => ({ useLocation: () => ({ ...nav }) }));
vi.mock("../mails/components/mails-list", () => ({
  MailsList: () => <a href="/mail/1">A mail</a>,
}));

beforeEach(() => {
  document.title = "";
  nav.path = "/";
  nav.route.mockReset();
  useSettingsStore.setState({ openNewMail: false });
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

function renderSidebar(mails: { id: number; is_read: boolean }[] = []) {
  const streams: { close: ReturnType<typeof vi.fn> }[] = [];
  vi.stubGlobal(
    "EventSource",
    class {
      addEventListener() {}
      close = vi.fn();
      constructor() {
        streams.push(this);
      }
    },
  );
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => ({ json: async () => mails })),
  );
  const client = new QueryClient();
  const app = () => (
    <QueryClientProvider client={client}>
      <Sidebar />
    </QueryClientProvider>
  );
  const { rerender } = render(app());
  return { streams, client, rerender: () => rerender(app()) };
}

const mails = [
  { id: 8, is_read: true },
  { id: 7, is_read: false },
];

test("mounting the sidebar never asks for notification permission", () => {
  const requestPermission = vi.fn();
  vi.stubGlobal("Notification", { permission: "default", requestPermission });
  renderSidebar();
  expect(requestPermission).not.toHaveBeenCalled();
});

// preact-iso routes a link click from a listener on window: a click stopped on the way up is
// followed by the browser instead, as a full page reload.
test("a click on a mail link reaches the router on window", () => {
  renderSidebar();
  const onClick = vi.fn((event: Event) => event.preventDefault());
  window.addEventListener("click", onClick);
  fireEvent.click(screen.getByText("A mail"));
  window.removeEventListener("click", onClick);
  expect(onClick).toHaveBeenCalledOnce();
});

// A page kept in the back/forward cache with its stream open holds one of the browser's 6
// connections to the host: the 6th page opened this way never loaded.
test("leaving the page closes the event stream, coming back reopens it", () => {
  const { streams } = renderSidebar();
  const pageShow = (persisted: boolean) =>
    window.dispatchEvent(Object.assign(new Event("pageshow"), { persisted }));

  pageShow(false);
  expect(streams).toHaveLength(1);

  window.dispatchEvent(new Event("pagehide"));
  expect(streams[0].close).toHaveBeenCalledOnce();

  pageShow(true);
  expect(streams).toHaveLength(2);
  expect(streams[1].close).not.toHaveBeenCalled();
});

// The tab title is set by the last effect of the sidebar: once it shows the unread count, the
// effects that could have navigated have run.
const unreadInTitle = (count: number) =>
  vi.waitFor(() => expect(document.title).toBe(`(${count}) mail-server-dev`));

test("auto-open on: loading the home page opens the latest mail, in place of the home page", async () => {
  useSettingsStore.setState({ openNewMail: true });
  renderSidebar(mails);
  await unreadInTitle(1);
  expect(nav.route).toHaveBeenCalledExactlyOnceWith("/mail/8", true);
});

test("auto-open off: loading the home page stays there", async () => {
  renderSidebar(mails);
  await unreadInTitle(1);
  expect(nav.route).not.toHaveBeenCalled();
});

test("auto-open on: loading a mail, then going to the home page, opens nothing else", async () => {
  useSettingsStore.setState({ openNewMail: true });
  nav.path = "/mail/7";
  const { client, rerender } = renderSidebar(mails);
  await unreadInTitle(1);
  nav.path = "/";
  rerender();
  client.setQueryData(["mails"], [{ id: 9, is_read: false }, ...mails]);
  await unreadInTitle(2);
  expect(nav.route).not.toHaveBeenCalled();
});

test("auto-open on: the list changing after arrival does not navigate again", async () => {
  useSettingsStore.setState({ openNewMail: true });
  const { client } = renderSidebar(mails);
  await unreadInTitle(1);
  client.setQueryData(["mails"], [{ id: 9, is_read: false }, ...mails]);
  await unreadInTitle(2);
  expect(nav.route).toHaveBeenCalledOnce();
});
