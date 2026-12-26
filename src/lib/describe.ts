// Says in a few words what a move does, so that an arrow is more than an order.

import { Chess, type Color } from "chess.js";

import {
  type Move,
  PIECE_NAMES,
  type PieceSymbol,
  play,
  type Square,
  withNumbers,
} from "./chess.ts";

export type MoveKind =
  "mate" | "promotion" | "capture" | "check" | "castle" | "attack" | "defend" | "move";

export const MOVE_EMOJI: Record<MoveKind, string> = {
  mate: "🏁",
  promotion: "🚀",
  capture: "⚔️",
  check: "⚡",
  castle: "🏰",
  attack: "🎯",
  defend: "🛡️",
  move: "👉",
};

export interface Description {
  kind: MoveKind;
  emoji: string;
  san: string;
  text: string;
}

const VALUES: Record<PieceSymbol, number> = { p: 1, n: 3, b: 3, r: 5, q: 9, k: 100 };
const CENTRE = new Set<Square>(["c4", "d4", "e4", "f4", "c5", "d5", "e5", "f5"]);

interface Piece {
  square: Square;
  type: PieceSymbol;
}

/** `line` is what the engine expects next, beginning with the move itself. */
export function describeMove(
  fen: string,
  uci: string,
  line: readonly string[] = [],
): Description {
  const before = new Chess(fen);
  const after = new Chess(fen);
  const move = play(after, uci);
  const [kind, text] =
    forcing(before, after, move) ?? positional(before, after, move, line);
  return { kind, emoji: MOVE_EMOJI[kind], san: move.san, text };
}

/** Moves that the opponent has to answer. */
function forcing(before: Chess, after: Chess, move: Move): [MoveKind, string] | null {
  if (after.isCheckmate()) return ["mate", "Checkmate."];
  const withCheck = after.inCheck() ? " with check" : "";
  if (move.promotion) {
    return [
      "promotion",
      `Turns the pawn into a ${PIECE_NAMES[move.promotion]}${withCheck}.`,
    ];
  }
  if (move.captured) return ["capture", `${captureText(before, move)}${withCheck}.`];
  if (after.inCheck()) return ["check", checkText(before, after, move)];
  return null;
}

function captureText(before: Chess, move: Move): string {
  if (move.isEnPassant()) return "Takes the pawn in passing";
  const captured = PIECE_NAMES[move.captured ?? "p"];
  const defended = before.isAttacked(move.to, flip(move.color));
  if (!defended) return `Takes the unprotected ${captured} on ${move.to}`;
  if (move.captured === move.piece) return `Trades ${captured}s on ${move.to}`;
  return `Takes the ${captured} on ${move.to}`;
}

function checkText(before: Chess, after: Chess, move: Move): string {
  const [king] = pieces(after, flip(move.color)).filter(({ type }) => type === "k");
  const checkers = king ? after.attackers(king.square, move.color) : [];
  if (checkers.length > 1) return "Double check. The king has to move.";
  const [threat] = newThreats(before, after, move);
  if (threat) return `Gives check and attacks ${name(threat)}.`;
  return checkers.includes(move.to) ? "Gives check." : "Uncovers a check.";
}

function positional(
  before: Chess,
  after: Chess,
  move: Move,
  line: readonly string[],
): [MoveKind, string] {
  if (move.isKingsideCastle() || move.isQueensideCastle()) {
    return ["castle", "Brings the king to safety and the rook into play."];
  }
  const [first, second] = newThreats(before, after, move);
  if (first && second) {
    return ["attack", `Fork: attacks ${name(first)} and ${name(second)}.`];
  }
  if (first) return ["attack", `Attacks ${name(first)}.`];
  const [saved] = savedPieces(before, after, move);
  if (saved) {
    return saved.square === move.from
      ? ["defend", `Brings the ${PIECE_NAMES[saved.type]} to safety.`]
      : ["defend", `Protects ${name(saved)}.`];
  }
  return ["move", quietText(before, after, move, line)];
}

function quietText(
  before: Chess,
  after: Chess,
  move: Move,
  line: readonly string[],
): string {
  const piece = PIECE_NAMES[move.piece];
  const homeRank = move.color === "w" ? "1" : "8";
  if ((move.piece === "n" || move.piece === "b") && move.from.endsWith(homeRank)) {
    return `Brings the ${piece} into play.`;
  }
  if (move.piece === "p" && isPassed(after, move)) return "Pushes the passed pawn.";
  if (move.piece === "p" && CENTRE.has(move.to)) return "Takes space in the centre.";
  if (move.piece === "r" && fileOf(move.from) !== fileOf(move.to)) {
    const file = pawnsOnFile(after, move.to);
    if (file.length === 0) return "Takes the open file.";
    if (!file.includes(move.color)) return "Takes the half-open file.";
  }
  if (line.length > 2) return `Plan: ${withNumbers(before.fen(), line.slice(0, 5))}`;
  return `Puts the ${piece} on a better square.`;
}

/** Valuable or unprotected pieces that the moved piece attacks now but not before. */
function newThreats(before: Chess, after: Chess, move: Move): Piece[] {
  const threatened = (chess: Chess, attacker: Square) =>
    pieces(chess, flip(move.color)).filter(({ square, type }) => {
      if (type === "k" || !chess.attackers(square, move.color).includes(attacker)) {
        return false;
      }
      const defended = chess.isAttacked(square, flip(move.color));
      return !defended || VALUES[type] > VALUES[move.piece];
    });
  const known = new Set(threatened(before, move.from).map(({ square }) => square));
  return threatened(after, move.to).filter(({ square }) => !known.has(square));
}

/** Own pieces that the opponent could have won before the move but not after it. */
function savedPieces(before: Chess, after: Chess, move: Move): Piece[] {
  return pieces(before, move.color).filter((piece) => {
    const now = piece.square === move.from ? { ...piece, square: move.to } : piece;
    return isHanging(before, piece, move.color) && !isHanging(after, now, move.color);
  });
}

function isHanging(chess: Chess, { square, type }: Piece, color: Color): boolean {
  if (type === "k") return false;
  const attackers = chess.attackers(square, flip(color));
  if (attackers.length === 0) return false;
  return (
    !chess.isAttacked(square, color) ||
    attackers.some((from) => VALUES[chess.get(from)?.type ?? "k"] < VALUES[type])
  );
}

function isPassed(chess: Chess, move: Move): boolean {
  const file = fileOf(move.to);
  const forward = move.color === "w" ? 1 : -1;
  const rank = Number(move.to[1]);
  // Only an advanced pawn is worth mentioning.
  if (move.color === "w" ? rank < 5 : rank > 4) return false;
  return pieces(chess, flip(move.color)).every(
    ({ square, type }) =>
      type !== "p" ||
      Math.abs(fileOf(square) - file) > 1 ||
      (Number(square[1]) - rank) * forward <= 0,
  );
}

function pawnsOnFile(chess: Chess, on: Square): Color[] {
  return (["w", "b"] as const).filter((color) =>
    pieces(chess, color).some(
      ({ square, type }) => type === "p" && fileOf(square) === fileOf(on),
    ),
  );
}

/** The most valuable piece comes first. */
function pieces(chess: Chess, color: Color): Piece[] {
  return chess
    .board()
    .flat()
    .filter((piece) => piece?.color === color)
    .map((piece) => piece as Piece)
    .sort((a, b) => VALUES[b.type] - VALUES[a.type]);
}

function fileOf(square: Square): number {
  return square.charCodeAt(0);
}

function name({ type, square }: Piece): string {
  return `the ${PIECE_NAMES[type]} on ${square}`;
}

function flip(color: Color): Color {
  return color === "w" ? "b" : "w";
}
