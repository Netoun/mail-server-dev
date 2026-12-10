import dayjs from "dayjs";
import relativeTime from "dayjs/plugin/relativeTime";
dayjs.extend(relativeTime);

/** List time: "now" under a minute, the time today, the date before. */
export const formatListTime = (date: Date, now = new Date()) => {
  const d = dayjs(date);
  if (now.getTime() - d.valueOf() < 60_000) return "now";
  return d.isSame(now, "day") ? d.format("HH:mm") : d.format("D MMM");
};

/** Detail time: "Today, 14:42" or "9 Dec 2026, 14:42", and how long ago. */
export const formatReceived = (date: Date, now = new Date()) => {
  const d = dayjs(date);
  const day = d.isSame(now, "day") ? "Today" : d.format("D MMM YYYY");
  return { at: `${day}, ${d.format("HH:mm")}`, ago: d.from(now) };
};

/** A mail stays highlighted as new for its first minute, while unread. */
export const isJustArrived = (date: Date, now = new Date()) =>
  now.getTime() - date.getTime() < 60_000;
