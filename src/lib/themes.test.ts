import { Chess } from "chess.js";
import { expect, test } from "vitest";

import {
  mateLength,
  PATTERNS,
  tellingThemes,
  THEME_GROUPS,
  themeText,
} from "./themes.ts";

test.each(Object.entries(PATTERNS))(
  "the example for %s is checkmate",
  (_, { example }) => {
    expect(new Chess(example).isCheckmate()).toBe(true);
  },
);

test("every theme is listed once", () => {
  const keys = [
    ...THEME_GROUPS.flatMap(({ themes }) => Object.keys(themes)),
    ...Object.keys(PATTERNS),
  ];
  expect(new Set(keys).size).toBe(keys.length);
  // Everything that the puzzle collection knows besides the mix.
  expect(keys).toHaveLength(63);
  for (const key of keys) expect(themeText(key).name).not.toBe(key);
});

test("a puzzle is described by its idea, not by its length", () => {
  const keys = ["endgame", "mateIn2", "sacrifice", "short", "smotheredMate"];
  expect(tellingThemes(keys)).toEqual(["smotheredMate", "sacrifice"]);
  expect(mateLength(keys)).toBe(2);
  expect(mateLength(["fork"])).toBeNull();
});
