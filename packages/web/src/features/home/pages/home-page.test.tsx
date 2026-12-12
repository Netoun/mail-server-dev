// @vitest-environment happy-dom
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { cleanup, fireEvent, render, screen } from "@testing-library/preact";
import { afterEach, expect, test, vi } from "vite-plus/test";

import { Home } from "./home-page";

// Class names are irrelevant here, and vanilla-extract output is not built in the test run.
vi.mock("./home-page.css", () => {
  const names = [
    "homeActivity",
    "homeChip",
    "homeChips",
    "homeCmd",
    "homeCode",
    "homeComment",
    "homeCopy",
    "homeCopyLabel",
    "homeKey",
    "homeLead",
    "homeLine",
    "homeLineAdded",
    "homePage",
    "homeTab",
    "homeTabs",
    "homeTitle",
    "homeValue",
    "homeWarning",
    "homeWindow",
  ];
  return Object.fromEntries(names.map((name) => [name, ""]));
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const CONFIG = {
  version: "1.2.3",
  smtpPort: "2525",
  apiPort: "1080",
  options: { staticDir: "/app/public", relay: false, smtpTls: false, smtpAuth: true },
};

function renderHome(mails: unknown[], config: unknown = CONFIG) {
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string) => ({
      status: 200,
      json: async () =>
        url.startsWith("api/config")
          ? config
          : url.startsWith("api/mails")
            ? mails
            : { mode: null, authenticated: true },
    })),
  );
  render(
    <QueryClientProvider client={new QueryClient()}>
      <Home />
    </QueryClientProvider>,
  );
}

const chip = (name: string) => screen.getByRole("button", { name: new RegExp(name) });
const pressed = (name: string) => chip(name).getAttribute("aria-pressed");
const panel = () => screen.getByRole("tabpanel").textContent;
const openTab = (name: string) => fireEvent.click(screen.getByRole("tab", { name }));

test("opens on the .env, with the options as this server runs", async () => {
  renderHome([]);
  expect((await screen.findByRole("heading", { level: 1 })).textContent).toBe(
    "Send mail to localhost:2525 and read it here",
  );
  expect(screen.getByRole("tab", { selected: true }).textContent).toBe(".env");
  expect(panel()).toContain("SMTP_PORT=2525");
  expect(panel()).toContain("SMTP_SECURE=false");
  expect(panel()).toContain("SMTP_USER=app");
  expect(pressed("SMTP login")).toBe("true");
  expect(pressed("TLS")).toBe("false");
  // Only the options this snippet depends on.
  expect(screen.queryByRole("button", { name: /Relay/ })).toBeNull();
  expect(await screen.findByText(/No mail yet/)).toBeTruthy();
});

test("an option rewrites every snippet", async () => {
  renderHome([]);
  fireEvent.click(await screen.findByRole("button", { name: /TLS/ }));
  expect(panel()).toContain("SMTP_SECURE=true");

  openTab("Send a test");
  expect(panel()).toContain("curl smtps://localhost:2525");
  expect(panel()).toContain("--user 'app:change-me'");

  openTab("Compose");
  // Served from localhost: the ports stay on 127.0.0.1.
  expect(panel()).toContain('"127.0.0.1:1025:1025"');
  expect(panel()).toContain('INCOMING_SECURE: "true"');
  fireEvent.click(chip("Auto-relay"));
  // Relaying every mail needs the outgoing server, so that one is turned on too.
  expect(pressed("^Relay")).toBe("true");
  expect(panel()).toContain("OUTGOING_HOST: smtp.example.com");
  expect(panel()).toContain('AUTO_RELAY: "true"');
});

test("warns when the inbox is open to the network without a login", async () => {
  renderHome([]);
  openTab((await screen.findByRole("tab", { name: "Compose" })).textContent!);
  fireEvent.click(chip("Open to the network"));
  expect(panel()).toContain('"1080:1080"');
  expect(screen.getByText(/Anyone on the network/)).toBeTruthy();
  fireEvent.click(chip("Inbox login"));
  expect(screen.queryByText(/Anyone on the network/)).toBeNull();
});

test("links the latest mail", async () => {
  renderHome([
    { id: 9, subject: "Newest", date: new Date().toISOString(), is_read: false },
    { id: 8, subject: "Older", date: new Date().toISOString(), is_read: true },
  ]);
  const link = (await screen.findByRole("link", { name: "Newest" })) as HTMLAnchorElement;
  expect(link.getAttribute("href")).toBe("/mail/9");
  expect(link.parentElement?.textContent).toContain("2 mails, 1 unread");
});

test("shows the fault rules file when SMTP_FAULT_RULES is set", async () => {
  renderHome([], { ...CONFIG, options: { ...CONFIG.options, faultRules: "/etc/faults.json" } });
  expect(await screen.findByText("/etc/faults.json")).toBeTruthy();
  expect(screen.getByText("SMTP faults")).toBeTruthy();
});
