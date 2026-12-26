import "./eval-bar.css";

import { formatScore, whiteChances } from "../lib/score.ts";
import type { Score, Side } from "../lib/types.ts";

/** Shows who is better. The player's colour is at the bottom, as on the board. */
export function EvalBar({
  score,
  orientation,
}: {
  score: Score | null;
  orientation: Side;
}) {
  const white = score ? whiteChances(score) : 50;
  const text = score ? formatScore(score) : "";
  return (
    <div
      className="eval-bar"
      data-orientation={orientation}
      role="meter"
      aria-label="White's chances"
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(white)}
      aria-valuetext={score ? `${text} for White` : "unknown"}
    >
      <div className="eval-bar-white" style={{ transform: `scaleY(${white / 100})` }} />
      <span className="eval-bar-score" data-on={white >= 50 ? "white" : "black"}>
        {text}
      </span>
    </div>
  );
}
