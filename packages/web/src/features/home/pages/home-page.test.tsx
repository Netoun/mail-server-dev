// @vitest-environment happy-dom
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { cleanup, render, screen } from "@testing-library/preact";
import { afterEach, expect, test, vi } from "vite-plus/test";

import { Home } from "./home-page";

vi.mock("./home-page.css", () => ({ homePageStyles: "" }));

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

test("shows the real SMTP port, the version and the client settings", async () => {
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
  expect(await screen.findByText("Now receiving all emails on port 2525")).toBeTruthy();
  expect(screen.getByText("Version 1.2.3")).toBeTruthy();
  expect(screen.getByText("localhost")).toBeTruthy();
  expect(screen.getByText("2525")).toBeTruthy();
});
