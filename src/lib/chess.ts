// Small helpers around chess.js. Moves travel in engine notation, such as `e7e8q`.

import { Chess, type Color, type Move, type PieceSymbol, type Square } from "chess.js";

import type { Side } from "./types.ts";

export type { Move, PieceSymbol, Square };

export const START_FEN = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

/** A position and the moves that were played from there. */
export interface Line {
  readonly start: string;
  readonly moves: readonly string[];
}

export const NEW_LINE: Line = { start: START_FEN, moves: [] };

export const PIECE_NAMES: Record<PieceSymbol, string> = {
  p: "pawn",
  n: "knight",
  b: "bishop",
  r: "rook",
  q: "queen",
  k: "king",
};

export function other(side: Side): Side {
  return side === "white" ? "black" : "white";
}

export function toColor(side: Side): Color {
  return side === "white" ? "w" : "b";
}

export function toSide(color: Color): Side {
  return color === "w" ? "white" : "black";
}

export function sideToMove(fen: string): Side {
  return fen.split(" ")[1] === "b" ? "black" : "white";
}

export function origin(uci: string): Square {
  return uci.slice(0, 2) as Square;
}

export function target(uci: string): Square {
  return uci.slice(2, 4) as Square;
}

/** Plays a move on the board. Throws if it is not legal. */
export function play(chess: Chess, uci: string): Move {
  const promotion = uci[4];
  return chess.move({
    from: origin(uci),
    to: target(uci),
    ...(promotion !== undefined && { promotion }),
  });
}

/** The moves of a line with everything chess.js knows about them. */
export function replay(line: Line): Move[] {
  const chess = new Chess(line.start);
  return line.moves.map((uci) => play(chess, uci));
}

/** The position after the first `ply` moves. */
export function fenAt(start: string, moves: readonly Move[], ply: number): string {
  return moves[ply - 1]?.after ?? start;
}

export function sanOf(fen: string, uci: string): string {
  return play(new Chess(fen), uci).san;
}

export type Ending =
  | { kind: "checkmate"; winner: Side }
  | { kind: "stalemate" | "material" | "repetition" | "fiftyMoves" };

/** Why the game is over, or nothing if it goes on. */
export function endingOf(line: Line): Ending | null {
  const chess = new Chess(line.start);
  for (const uci of line.moves) play(chess, uci);
  if (chess.isCheckmate()) {
    return { kind: "checkmate", winner: other(toSide(chess.turn())) };
  }
  if (chess.isStalemate()) return { kind: "stalemate" };
  if (chess.isInsufficientMaterial()) return { kind: "material" };
  if (chess.isThreefoldRepetition()) return { kind: "repetition" };
  if (chess.isDrawByFiftyMoves()) return { kind: "fiftyMoves" };
  return null;
}

/** Such as `12.` for White and `12…` for Black. */
export function moveNumber(fen: string): string {
  return `${fen.split(" ")[5] ?? "1"}${sideToMove(fen) === "white" ? "." : "…"}`;
}

/** Writes moves the way chess books do: `12. Nf3 Nc6 13. Bb5`. */
export function withNumbers(fen: string, sans: readonly string[]): string {
  let number = Number(fen.split(" ")[5] ?? "1");
  let white = sideToMove(fen) === "white";
  const words: string[] = [];
  sans.forEach((san, index) => {
    // The fixed space keeps a move and its number on the same line.
    if (white) words.push(`${number}.\u00a0${san}`);
    else words.push(index === 0 ? `${number}…\u00a0${san}` : san);
    if (!white) number += 1;
    white = !white;
  });
  return words.join(" ");
}
