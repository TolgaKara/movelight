import { expect, it } from "vitest";

import capability from "../src-tauri/capabilities/main.json" with { type: "json" };

const sources = import.meta.glob<string>("./**/*.{ts,tsx}", {
  query: "?raw",
  import: "default",
  eager: true,
});

// A forbidden address would do nothing at all when it is clicked.
it("opens only addresses that the window may open", () => {
  const allowed = capability.permissions.flatMap((permission) =>
    typeof permission === "string"
      ? []
      : permission.allow.map(({ url }) => new URL(url).origin),
  );
  const used = Object.values(sources).flatMap(
    (text) => text.match(/https:\/\/[\w.-]+/g) ?? [],
  );
  expect(new Set(used).size).toBeGreaterThan(2);
  expect(used.filter((origin) => !allowed.includes(origin))).toEqual([]);
});
