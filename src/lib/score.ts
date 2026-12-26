import type { Score, Side } from "./types.ts";

/** White's chances from 0 to 100, with the curve that crates/core/src/score.rs uses. */
export function whiteChances(score: Score): number {
  if (score.kind === "mate") return score.value > 0 ? 100 : 0;
  return (
    100 / (1 + Math.exp(-0.003_682_08 * Math.max(-1000, Math.min(1000, score.value))))
  );
}

export function chancesFor(score: Score, side: Side): number {
  const white = whiteChances(score);
  return side === "white" ? white : 100 - white;
}

/** In pawns from White's point of view, such as `+1.3`, or `#4` for mate in four. */
export function formatScore(score: Score): string {
  if (score.kind === "mate") {
    return score.value > 0 ? `#${score.value}` : `−#${-score.value}`;
  }
  const pawns = (Math.abs(score.value) / 100).toFixed(1);
  if (pawns === "0.0") return pawns;
  return `${score.value > 0 ? "+" : "−"}${pawns}`;
}

/** Moves until `side` gives checkmate, if it can force that. */
export function mateFor(score: Score, side: Side): number | null {
  if (score.kind !== "mate") return null;
  const moves = side === "white" ? score.value : -score.value;
  return moves > 0 ? moves : null;
}
