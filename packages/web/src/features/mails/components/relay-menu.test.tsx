// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/preact";
import { afterEach, expect, test, vi } from "vite-plus/test";

import { RelayMenu } from "./relay-menu";

vi.mock("./relay-menu.css", () => ({
  relayMenu: "",
  relayButtons: "",
  relayNote: "",
  relayCode: "",
}));

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test("both actions are disabled when relay is not configured", () => {
  render(<RelayMenu mailId="3" enabled={false} />);
  expect((screen.getByRole("button", { name: "Relay" }) as HTMLButtonElement).disabled).toBe(true);
  expect((screen.getByRole("button", { name: "Relay to..." }) as HTMLButtonElement).disabled).toBe(
    true,
  );
});

test("Relay posts after a confirmation and shows the success", async () => {
  const fetchMock = vi.fn().mockResolvedValue(new Response(null, { status: 200 }));
  vi.stubGlobal("fetch", fetchMock);
  window.confirm = vi.fn(() => true);
  render(<RelayMenu mailId="3" enabled />);
  fireEvent.click(screen.getByRole("button", { name: "Relay" }));
  await waitFor(() => expect(screen.getByRole("status").textContent).toBe("Relayed"));
  expect(fetchMock).toHaveBeenCalledWith("api/mails/3/relay", { method: "POST" });
});

test("Relay does nothing when the confirmation is refused", () => {
  const fetchMock = vi.fn();
  vi.stubGlobal("fetch", fetchMock);
  window.confirm = vi.fn(() => false);
  render(<RelayMenu mailId="3" enabled />);
  fireEvent.click(screen.getByRole("button", { name: "Relay" }));
  expect(fetchMock).not.toHaveBeenCalled();
});

test("Relay to... posts to the typed address and shows a server error", async () => {
  const fetchMock = vi.fn().mockResolvedValue(new Response("refused", { status: 502 }));
  vi.stubGlobal("fetch", fetchMock);
  window.prompt = vi.fn(() => "z@example.com");
  render(<RelayMenu mailId="3" enabled />);
  fireEvent.click(screen.getByRole("button", { name: "Relay to..." }));
  await waitFor(() => expect(screen.getByRole("status").textContent).toBe("Relay failed: refused"));
  expect(fetchMock).toHaveBeenCalledWith("api/mails/3/relay/z%40example.com", { method: "POST" });
});
