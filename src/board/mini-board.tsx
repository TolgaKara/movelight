import "./mini-board.css";

import type { Square } from "../lib/chess.ts";
import { drawingOf } from "./drawings.ts";
import { cellOf, translate } from "./geometry.ts";
import { parse } from "./placement.ts";

/** All dark squares as one shape, which stays sharp at every size. */
const DARK_SQUARES = Array.from({ length: 32 }, (_, index) => {
  const row = Math.floor(index / 4);
  return `M${(index % 4) * 2 + ((row + 1) % 2)} ${row}h1v1h-1z`;
}).join("");

/** A small diagram that nobody can play on. */
export function MiniBoard({
  fen,
  label,
  alarm,
}: {
  fen: string;
  label: string;
  /** Marks a square in red, such as that of a king in checkmate. */
  alarm?: Square | undefined;
}) {
  const at = (square: Square) => ({ transform: translate(cellOf(square, "white")) });
  return (
    <div className="mini-board" role="img" aria-label={label}>
      <svg viewBox="0 0 8 8" shapeRendering="crispEdges" aria-hidden>
        <path d={DARK_SQUARES} />
      </svg>
      {alarm && <span className="mini-board-alarm" style={at(alarm)} />}
      {[...parse(fen)].map(([square, piece]) => (
        <img
          key={square}
          src={drawingOf(piece)}
          alt=""
          draggable={false}
          style={at(square)}
        />
      ))}
    </div>
  );
}

export function kingOf(fen: string, color: "w" | "b"): Square | undefined {
  return [...parse(fen)].find(([, piece]) => piece === `${color}K`)?.[0];
}
