import { expect, test } from "vitest";

import { START_FEN } from "./chess.ts";
import { describeMove } from "./describe.ts";

test.each([
  // [what it shows, position, move, kind, text]
  ["mate", "6k1/5ppp/8/8/8/8/8/K2R4 w - - 0 1", "d1d8", "mate", "Checkmate."],
  [
    "promotion with check",
    "7k/P7/8/8/8/8/8/K7 w - - 0 1",
    "a7a8q",
    "promotion",
    "Turns the pawn into a queen with check.",
  ],
  [
    "a free piece",
    "4k3/8/8/3n4/8/8/8/K2R4 w - - 0 1",
    "d1d5",
    "capture",
    "Takes the unprotected knight on d5.",
  ],
  [
    "a trade",
    "4k3/8/4p3/3n4/8/2N5/8/K7 w - - 0 1",
    "c3d5",
    "capture",
    "Trades knights on d5.",
  ],
  [
    "a protected piece of another kind",
    "4k3/8/4p3/3n4/8/8/8/K2R4 w - - 0 1",
    "d1d5",
    "capture",
    "Takes the knight on d5.",
  ],
  [
    "en passant",
    "4k3/8/8/3pP3/8/8/8/K7 w - d6 0 1",
    "e5d6",
    "capture",
    "Takes the pawn in passing.",
  ],
  [
    "a check that also attacks",
    "r3k3/8/8/1N6/8/8/8/7K w - - 0 1",
    "b5c7",
    "check",
    "Gives check and attacks the rook on a8.",
  ],
  [
    "a discovered check",
    "4k3/8/8/8/4N3/8/8/K3R3 w - - 0 1",
    "e4g3",
    "check",
    "Uncovers a check.",
  ],
  [
    "a double check",
    "4k3/8/8/8/4N3/8/8/K3R3 w - - 0 1",
    "e4f6",
    "check",
    "Double check. The king has to move.",
  ],
  [
    "castling",
    "4k3/8/8/8/8/8/8/4K2R w K - 0 1",
    "e1g1",
    "castle",
    "Brings the king to safety and the rook into play.",
  ],
  [
    "an attack on a pawn that nobody protects",
    "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2",
    "g1f3",
    "attack",
    "Attacks the pawn on e5.",
  ],
  [
    "a fork",
    "r3r2k/8/8/1N6/8/8/8/7K w - - 0 1",
    "b5c7",
    "attack",
    "Fork: attacks the rook on a8 and the rook on e8.",
  ],
  [
    "a fork by a pawn",
    "3k4/8/8/2r1b3/8/3P4/8/K7 w - - 0 1",
    "d3d4",
    "attack",
    "Fork: attacks the rook on c5 and the bishop on e5.",
  ],
  [
    "a piece that is protected",
    "3k4/8/8/8/4n2b/8/3P4/K3N3 b - - 0 1",
    "h4e1",
    "capture",
    "Takes the unprotected knight on e1.",
  ],
  [
    "a piece that runs away",
    "3k4/8/8/2p5/3N4/8/8/K7 w - - 0 1",
    "d4f3",
    "defend",
    "Brings the knight to safety.",
  ],
  [
    "a protected pawn",
    "rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2",
    "b8c6",
    "defend",
    "Protects the pawn on e5.",
  ],
  ["space in the centre", START_FEN, "e2e4", "move", "Takes space in the centre."],
  ["development", START_FEN, "b1c3", "move", "Brings the knight into play."],
  [
    "a passed pawn",
    "3k4/8/8/P7/8/8/8/K7 w - - 0 1",
    "a5a6",
    "move",
    "Pushes the passed pawn.",
  ],
  [
    "an open file",
    "3k4/1p6/8/8/8/8/1P6/K1R5 w - - 0 1",
    "c1e1",
    "move",
    "Takes the open file.",
  ],
])("explains %s", (_, fen, uci, kind, text) => {
  expect(describeMove(fen, uci)).toMatchObject({ kind, text });
});

test("falls back to the plan of the engine", () => {
  const fen = "3k4/1p6/8/8/8/8/1P6/K1R5 w - - 0 12";
  const line = ["Kb1", "b6", "Kc2", "b5"];
  expect(describeMove(fen, "a1b1", line)).toMatchObject({
    kind: "move",
    text: "Plan: 12.\u00a0Kb1 b6 13.\u00a0Kc2 b5",
  });
});
