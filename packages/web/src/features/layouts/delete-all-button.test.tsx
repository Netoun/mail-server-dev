// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen } from "@testing-library/preact";
import { act } from "preact/test-utils";
import { afterEach, beforeEach, expect, test, vi } from "vite-plus/test";

import { DeleteAllButton } from "./delete-all-button";

vi.mock("./delete-all-button.css", () => ({ deleteAllButton: "" }));

beforeEach(() => vi.useFakeTimers());
afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

test("the first click asks for confirmation without deleting", () => {
  const onConfirm = vi.fn();
  render(<DeleteAllButton onConfirm={onConfirm} />);
  fireEvent.click(screen.getByRole("button", { name: "Delete all emails" }));
  expect(onConfirm).not.toHaveBeenCalled();
  expect(screen.getByRole("button", { name: "Click again to confirm" })).toBeTruthy();
});

test("a second click within 2 s deletes", () => {
  const onConfirm = vi.fn();
  render(<DeleteAllButton onConfirm={onConfirm} />);
  fireEvent.click(screen.getByRole("button"));
  act(() => {
    vi.advanceTimersByTime(1900);
  });
  fireEvent.click(screen.getByRole("button"));
  expect(onConfirm).toHaveBeenCalledTimes(1);
  expect(screen.getByRole("button", { name: "Delete all emails" })).toBeTruthy();
});

test("the request expires after 2 s", () => {
  const onConfirm = vi.fn();
  render(<DeleteAllButton onConfirm={onConfirm} />);
  fireEvent.click(screen.getByRole("button"));
  act(() => {
    vi.advanceTimersByTime(2100);
  });
  expect(screen.getByRole("button", { name: "Delete all emails" })).toBeTruthy();
  fireEvent.click(screen.getByRole("button"));
  expect(onConfirm).not.toHaveBeenCalled();
});
