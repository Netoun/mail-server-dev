import { expect, test } from "vite-plus/test";
import { formatListTime, formatReceived } from "./date";

const now = new Date(2026, 11, 9, 14, 44, 0);

test("list time is now, then the time today, then the date", () => {
  expect(formatListTime(new Date(2026, 11, 9, 14, 43, 30), now)).toBe("now");
  expect(formatListTime(new Date(2026, 11, 9, 9, 5), now)).toBe("09:05");
  expect(formatListTime(new Date(2026, 11, 8, 23, 59), now)).toBe("8 Dec");
});

test("received time names the day and how long ago", () => {
  expect(formatReceived(new Date(2026, 11, 9, 14, 42), now)).toEqual({
    at: "Today, 14:42",
    ago: "2 minutes ago",
  });
  expect(formatReceived(new Date(2026, 10, 30, 8, 0), now).at).toBe("30 Nov 2026, 08:00");
});
