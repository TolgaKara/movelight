import "./scoresheet.css";

import { memo, useEffect, useRef } from "react";

import { sideToMove } from "../lib/chess.ts";
import type { Verdict } from "../lib/types.ts";
import { VERDICTS } from "../lib/verdicts.ts";

interface ScoresheetProps {
  /** The position that the moves start from. */
  start: string;
  sans: readonly string[];
  /** The number of moves that are on the board at the moment. */
  ply: number;
  onSelect: (ply: number) => void;
  /** By the number of the move, counted from 1. */
  verdicts?: ReadonlyMap<number, Verdict>;
}

const NO_VERDICTS = new Map<number, Verdict>();

/** The moves in two columns, like on the paper that players fill in. */
export const Scoresheet = memo(function Scoresheet({
  start,
  sans,
  ply,
  onSelect,
  verdicts = NO_VERDICTS,
}: ScoresheetProps) {
  const list = useRef<HTMLOListElement>(null);
  useEffect(() => {
    const sheet = list.current;
    if (!sheet) return;
    // It also runs when something above the sheet appears and makes the sheet smaller.
    const observer = new ResizeObserver(() => {
      showCurrentMove(sheet);
    });
    observer.observe(sheet);
    return () => {
      observer.disconnect();
    };
  }, [ply, sans.length]);

  // An empty sheet would only be a white box.
  if (sans.length === 0) return <div className="scoresheet-space" />;

  const first = Number(start.split(" ")[5] ?? "1");
  // Black's first move stands in the right column.
  const offset = sideToMove(start) === "white" ? 0 : 1;
  const rows = Math.ceil((sans.length + offset) / 2);

  const cell = (index: number) => {
    const san = sans[index];
    if (san === undefined) return <span />;
    const verdict = verdicts.get(index + 1);
    return (
      <button
        type="button"
        className="scoresheet-move"
        aria-current={index + 1 === ply ? "step" : undefined}
        onClick={() => {
          onSelect(index + 1);
        }}
      >
        {san}
        {verdict && (
          <span
            role="img"
            aria-label={VERDICTS[verdict].name}
            title={VERDICTS[verdict].name}
          >
            {VERDICTS[verdict].emoji}
          </span>
        )}
      </button>
    );
  };

  return (
    <ol ref={list} className="scoresheet" aria-label="Moves">
      {Array.from({ length: rows }, (_, row) => (
        <li key={row}>
          <span className="scoresheet-number">{first + row}</span>
          {cell(row * 2 - offset)}
          {cell(row * 2 + 1 - offset)}
        </li>
      ))}
    </ol>
  );
});

/** Unlike `scrollIntoView`, this never moves the panel around the sheet. */
function showCurrentMove(sheet: HTMLElement): void {
  const move = sheet.querySelector("[aria-current]");
  if (!move) {
    sheet.scrollTop = 0;
    return;
  }
  const { top, bottom } = move.getBoundingClientRect();
  const frame = sheet.getBoundingClientRect();
  if (top < frame.top) sheet.scrollTop -= frame.top - top + 1;
  else if (bottom > frame.bottom) sheet.scrollTop += bottom - frame.bottom + 1;
}
