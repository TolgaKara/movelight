import "./table.css";

import type { ReactNode } from "react";

import { Board, type BoardProps } from "../board/board.tsx";
import type { Score } from "../lib/types.ts";
import { EvalBar } from "./eval-bar.tsx";

interface TableProps {
  board: BoardProps;
  /** Leave it out where the evaluation would give something away. */
  score?: Score | null | undefined;
  children: ReactNode;
}

/** The arrangement that all exercises share: the board, and beside it what to do. */
export function Table({ board, score, children }: TableProps) {
  return (
    <div className="table">
      <div className="table-board">
        <div>
          {score !== undefined && (
            <EvalBar score={score} orientation={board.orientation} />
          )}
          <Board {...board} />
        </div>
      </div>
      <div className="table-side">{children}</div>
    </div>
  );
}
