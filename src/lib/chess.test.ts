import { expect, test } from "vitest";

import {
  endingOf,
  fenAt,
  NEW_LINE,
  replay,
  sanOf,
  START_FEN,
  withNumbers,
} from "./chess.ts";
import { chancesFor, formatScore, mateFor } from "./score.ts";

const line = (...moves: string[]) => ({ ...NEW_LINE, moves });

test("a line can be stepped through", () => {
  const moves = replay(line("e2e4", "e7e5", "g1f3"));
  expect(moves.map((move) => move.san)).toEqual(["e4", "e5", "Nf3"]);
  expect(fenAt(START_FEN, moves, 0)).toBe(START_FEN);
  expect(fenAt(START_FEN, moves, 3)).toMatch(/^rnbqkbnr\/pppp1ppp\/8\/4p3\/4P3\/5N2/);
  expect(() => replay(line("e2e5"))).toThrow();
});

test("promotions name the new piece", () => {
  expect(sanOf("7k/P7/8/8/8/8/8/K7 w - - 0 1", "a7a8n")).toBe("a8=N");
});

test("the end of a game is recognised", () => {
  expect(endingOf(NEW_LINE)).toBeNull();
  expect(endingOf(line("f2f3", "e7e5", "g2g4", "d8h4"))).toEqual({
    kind: "checkmate",
    winner: "black",
  });
  const back = ["g1f3", "g8f6", "f3g1", "f6g8"];
  expect(endingOf(line(...back))).toBeNull();
  expect(endingOf(line(...back, ...back))).toEqual({ kind: "repetition" });
  expect(endingOf({ start: "7k/5Q2/8/8/8/8/8/K7 b - - 0 1", moves: [] })).toEqual({
    kind: "stalemate",
  });
  expect(endingOf({ start: "7k/8/8/8/8/8/8/K6B w - - 0 1", moves: [] })).toEqual({
    kind: "material",
  });
});

test("moves are numbered like in books", () => {
  expect(withNumbers(START_FEN, ["e4", "e5", "Nf3"])).toBe("1.\u00a0e4 e5 2.\u00a0Nf3");
  const black = "4k3/8/8/8/8/8/8/4K3 b - - 0 7";
  expect(withNumbers(black, ["Kd7", "Kd2", "Kd6"])).toBe("7…\u00a0Kd7 8.\u00a0Kd2 Kd6");
});

test("scores are written from White's side and chances from the player's", () => {
  expect(formatScore({ kind: "cp", value: 134 })).toBe("+1.3");
  expect(formatScore({ kind: "cp", value: -40 })).toBe("−0.4");
  expect(formatScore({ kind: "cp", value: -4 })).toBe("0.0");
  expect(formatScore({ kind: "mate", value: 4 })).toBe("#4");
  expect(formatScore({ kind: "mate", value: -2 })).toBe("−#2");
  expect(chancesFor({ kind: "cp", value: 0 }, "black")).toBe(50);
  expect(chancesFor({ kind: "cp", value: 200 }, "white")).toBeCloseTo(67.6, 1);
  expect(chancesFor({ kind: "mate", value: -3 }, "black")).toBe(100);
  expect(mateFor({ kind: "mate", value: -3 }, "black")).toBe(3);
  expect(mateFor({ kind: "mate", value: -3 }, "white")).toBeNull();
});
