import type { Verdict } from "./types.ts";

export const VERDICTS: Record<Verdict, { emoji: string; name: string }> = {
  book: { emoji: "📖", name: "Book move" },
  best: { emoji: "✅", name: "Best move" },
  good: { emoji: "👍", name: "Good move" },
  inaccuracy: { emoji: "⚠️", name: "Inaccuracy" },
  mistake: { emoji: "❌", name: "Mistake" },
  blunder: { emoji: "💥", name: "Blunder" },
};

/** Whether a better move is worth pointing out. */
export function isPoor(verdict: Verdict): boolean {
  return verdict === "inaccuracy" || verdict === "mistake" || verdict === "blunder";
}
