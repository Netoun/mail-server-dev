// @vitest-environment happy-dom
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { cleanup, fireEvent, render, screen } from "@testing-library/preact";
import { afterEach, expect, test, vi } from "vite-plus/test";

import { Sidebar } from "./sidebar";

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
vi.mock("preact-iso", () => ({ useLocation: () => ({ url: "/", route: vi.fn() }) }));
vi.mock("../mails/components/mails-list", () => ({
  MailsList: () => <a href="/mail/1">A mail</a>,
}));

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

function renderSidebar() {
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
    vi.fn(async () => ({ json: async () => [] })),
  );
  render(
    <QueryClientProvider client={new QueryClient()}>
      <Sidebar />
    </QueryClientProvider>,
  );
  return streams;
}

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
  const streams = renderSidebar();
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
