// @vitest-environment happy-dom
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { cleanup, render, screen } from "@testing-library/preact";
import { afterEach, expect, test, vi } from "vite-plus/test";

import { Home } from "./home-page";

// Class names are irrelevant here, and vanilla-extract output is not built in the test run.
vi.mock("./home-page.css", () => ({
  homePage: "",
  homeStage: "",
  homeIntro: "",
  homeTitle: "",
  homeLead: "",
  homeFacts: "",
  homeSnippets: "",
  homeSnippet: "",
  homeSnippetHead: "",
  homeCopy: "",
  homeCode: "",
  homeKey: "",
  homeValue: "",
  homeComment: "",
}));

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

test("shows the real host and SMTP port, the version and the client settings", async () => {
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => ({
      json: async () => ({
        version: "1.2.3",
        smtpPort: "2525",
        apiPort: "1080",
        options: { staticDir: "/app/public" },
      }),
    })),
  );
  render(
    <QueryClientProvider client={new QueryClient()}>
      <Home />
    </QueryClientProvider>,
  );
  expect(await screen.findByText("1.2.3")).toBeTruthy();
  expect(screen.getByRole("heading").textContent).toBe(
    "Send mail to localhost:2525 and read it here",
  );
  expect(screen.getByText("localhost")).toBeTruthy();
  expect(screen.getByText("SMTP port").nextElementSibling?.textContent).toBe("2525");
  // The .env snippet uses the same port.
  expect(document.body.textContent).toContain("SMTP_PORT=2525");
});

test("shows the fault rules file when SMTP_FAULT_RULES is set", async () => {
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => ({
      json: async () => ({
        version: "1.2.3",
        smtpPort: "2525",
        apiPort: "1080",
        options: { staticDir: "/app/public", relay: false, faultRules: "/etc/faults.json" },
      }),
    })),
  );
  render(
    <QueryClientProvider client={new QueryClient()}>
      <Home />
    </QueryClientProvider>,
  );
  expect(await screen.findByText("/etc/faults.json")).toBeTruthy();
  expect(screen.getByText("SMTP faults")).toBeTruthy();
});
