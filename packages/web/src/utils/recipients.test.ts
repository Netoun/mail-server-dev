import { expect, test } from "vite-plus/test";

import { formatRecipients, toSummary } from "./recipients";

const a = { address: "a@example.com", name: "Ann" };
const b = { address: "b@example.com", name: "" };
const c = { address: "c@example.com", name: "" };

test("the list shows the first recipient and the count of the others", () => {
  expect(toSummary([a, b, c])).toBe("Ann +2");
  expect(toSummary([b])).toBe("b@example.com");
  expect(toSummary([])).toBe("");
});

test("the detail lists every recipient with its name when there is one", () => {
  expect(formatRecipients([a, b])).toBe("Ann <a@example.com>, b@example.com");
});
