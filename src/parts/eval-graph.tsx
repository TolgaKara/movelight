import "./eval-graph.css";

import { memo, type PointerEvent, useState } from "react";

import type { Verdict } from "../lib/types.ts";
import { isPoor, VERDICTS } from "../lib/verdicts.ts";

interface EvalGraphProps {
  /** White's chances after each move, beginning with the starting position. */
  chances: readonly number[];
  /** The names of the moves, for the text next to the pointer. */
  labels: readonly string[];
  verdicts: ReadonlyMap<number, Verdict>;
  ply: number;
  onSelect: (ply: number) => void;
}

/** The course of a game: the light area is White's share, like on the bar at the board. */
export const EvalGraph = memo(function EvalGraph({
  chances,
  labels,
  verdicts,
  ply,
  onSelect,
}: EvalGraphProps) {
  const [hovered, setHovered] = useState<number | null>(null);
  const last = Math.max(1, chances.length - 1);
  const line = chances.map((white, index) => `${index} ${100 - white}`).join("L");
  const shown = hovered ?? ply;
  const describe = (index: number) =>
    `${index === 0 ? "Start" : labels[index - 1]}: White ${Math.round(chances[index] ?? 50)} %`;

  function plyAt(event: PointerEvent<HTMLElement>): number {
    const box = event.currentTarget.getBoundingClientRect();
    const share = (event.clientX - box.left) / box.width;
    return Math.max(0, Math.min(last, Math.round(share * last)));
  }

  return (
    <div
      className="eval-graph"
      role="slider"
      tabIndex={0}
      aria-label="Course of the game"
      aria-valuemin={0}
      aria-valuemax={last}
      aria-valuenow={ply}
      aria-valuetext={describe(ply)}
      onPointerMove={(event) => {
        setHovered(plyAt(event));
      }}
      onPointerLeave={() => {
        setHovered(null);
      }}
      onPointerDown={(event) => {
        onSelect(plyAt(event));
      }}
    >
      <svg viewBox={`0 0 ${last} 100`} preserveAspectRatio="none" aria-hidden>
        <path className="eval-graph-white" d={`M0 100L${line}L${last} 100Z`} />
        <path className="eval-graph-middle" d={`M0 50H${last}`} />
      </svg>
      {[...verdicts]
        .filter(([, verdict]) => isPoor(verdict) && verdict !== "inaccuracy")
        .map(([at, verdict]) => (
          <span
            key={at}
            className="eval-graph-mark"
            data-verdict={verdict}
            title={VERDICTS[verdict].name}
            style={{
              left: `${(at / last) * 100}%`,
              top: `${100 - (chances[at] ?? 50)}%`,
            }}
          />
        ))}
      <span className="eval-graph-line" style={{ left: `${(shown / last) * 100}%` }} />
      {hovered !== null && (
        <span
          className="eval-graph-text"
          style={{ left: `${(hovered / last) * 100}%` }}
          data-side={hovered > last / 2 ? "left" : "right"}
        >
          {describe(hovered)}
        </span>
      )}
    </div>
  );
});
