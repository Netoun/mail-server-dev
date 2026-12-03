// @vitest-environment happy-dom
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { cleanup, render } from "@testing-library/preact";
import { afterEach, expect, test, vi } from "vite-plus/test";

import { Sidebar } from "./sidebar";

vi.mock("./sidebar.css", () => ({
  sidebarStyles: "",
  sidebarHeader: "",
  sidebarHeaderTitle: "",
  sidebarContent: "",
  sidebarHeaderUnreadCount: "",
  sidebarOverlay: "",
  sidebarClose: "",
  sidebarSearch: "",
  sidebarSearchInput: "",
}));
vi.mock("./delete-all-button.css", () => ({ deleteAllButton: "", markAllReadButton: "" }));
vi.mock("preact-iso", () => ({ useLocation: () => ({ url: "/", route: vi.fn() }) }));
vi.mock("../mails/components/mails-list", () => ({ MailsList: () => null }));

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

test("mounting the sidebar never asks for notification permission", () => {
  const requestPermission = vi.fn();
  vi.stubGlobal("Notification", { permission: "default", requestPermission });
  vi.stubGlobal(
    "EventSource",
    class {
      addEventListener() {}
      close() {}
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
  expect(requestPermission).not.toHaveBeenCalled();
});
