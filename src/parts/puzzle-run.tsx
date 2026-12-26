import { type ReactNode, useEffect, useMemo, useRef, useState } from "react";

import { Chess } from "chess.js";

import { useApp } from "../lib/app.ts";
import { backend } from "../lib/backend.ts";
import {
  origin,
  other,
  play,
  replay,
  sideToMove,
  target,
  withNumbers,
} from "../lib/chess.ts";
import { describeMove } from "../lib/describe.ts";
import { useKeys, useLoad } from "../lib/hooks.ts";
import { playMove, playSound } from "../lib/sound.ts";
import { tellingThemes, themeText } from "../lib/themes.ts";
import type { Answered, Puzzle } from "../lib/types.ts";
import { moves as countMoves, MoveSign } from "./guide.tsx";
import { Sign } from "./sign.tsx";
import { Table } from "./table.tsx";

interface PuzzleRunProps {
  /** Finds the next puzzle, or nothing when there is none left. Has to be stable. */
  load: () => Promise<Puzzle | null>;
  /** What to say when there is none left. */
  empty: ReactNode;
  /** Shows how far it is to checkmate. Leave it out where that would be a hint. */
  showMate?: boolean;
  onAnswer?: (solved: boolean, answered: Answered | null) => void;
  /** Stands below the sign. */
  children?: ReactNode;
}

const FIRST_DELAY = 700;
const REPLY_DELAY = 450;
const MISTAKE_DELAY = 800;

/** One puzzle after another. */
export function PuzzleRun({
  load,
  empty,
  showMate = false,
  onAnswer,
  children,
}: PuzzleRunProps) {
  const { data: puzzle, error, loading, version, reload } = useLoad(load);
  if (error)
    return (
      <div className="page">{<Sign tone="stop" title="No puzzle" text={error} />}</div>
    );
  if (!puzzle) return loading ? null : <div className="page">{empty}</div>;
  return (
    <Attempt
      key={version}
      puzzle={puzzle}
      showMate={showMate}
      onAnswer={onAnswer}
      onNext={reload}
    >
      {children}
    </Attempt>
  );
}

function Attempt({
  puzzle,
  showMate,
  onAnswer,
  onNext,
  children,
}: {
  puzzle: Puzzle;
  showMate: boolean;
  onAnswer: PuzzleRunProps["onAnswer"];
  onNext: () => void;
  children: ReactNode;
}) {
  const { go } = useApp();
  // Lichess starts one move early, so that the player sees what the opponent did.
  const side = other(sideToMove(puzzle.startFen));
  const [played, setPlayed] = useState<readonly string[]>([]);
  const [trial, setTrial] = useState<string | null>(null);
  const [failed, setFailed] = useState(false);
  const [help, setHelp] = useState<"none" | "piece" | "move">("none");
  const [answered, setAnswered] = useState<Answered | null>(null);
  const startedAt = useRef(0);

  const moves = useMemo(
    () => replay({ start: puzzle.startFen, moves: played }),
    [puzzle, played],
  );
  const fen = moves.at(-1)?.after ?? puzzle.startFen;
  const next = puzzle.moves[played.length];
  const done = next === undefined;
  const opponentsTurn = played.length % 2 === 0 && !done;

  useEffect(() => {
    if (!opponentsTurn) return;
    const timer = setTimeout(
      () => {
        if (played.length === 0) startedAt.current = performance.now();
        setPlayed([...played, next]);
      },
      played.length === 0 ? FIRST_DELAY : REPLY_DELAY,
    );
    return () => {
      clearTimeout(timer);
    };
  }, [opponentsTurn, next, played]);

  const last = moves.at(-1);
  useEffect(() => {
    if (last) playMove(last.san);
  }, [last]);

  function answer(solved: boolean) {
    const millis = Math.round(performance.now() - startedAt.current);
    backend.answerPuzzle(puzzle.name, solved, millis).then(
      (result) => {
        setAnswered(result);
        onAnswer?.(solved, result);
      },
      () => {
        // The puzzle can be solved all the same, it just does not count.
      },
    );
  }

  function fail() {
    if (failed) return;
    setFailed(true);
    answer(false);
  }

  function tryMove(uci: string) {
    const isLast = played.length === puzzle.moves.length - 1;
    // Lichess accepts every checkmate at the end, not only the one it expects.
    if (uci === next || (isLast && isMate(fen, uci))) {
      setPlayed([...played, uci]);
      setHelp("none");
      if (isLast) {
        playSound("right");
        if (!failed) answer(true);
      }
      return;
    }
    setTrial(uci);
    playSound("wrong");
    setTimeout(() => {
      setTrial(null);
    }, MISTAKE_DELAY);
    fail();
  }

  function askForHelp() {
    if (done || opponentsTurn) return;
    if (help === "none") {
      setHelp("piece");
    } else {
      setHelp("move");
      fail();
    }
  }

  useKeys((key) => {
    if (done && (key === "Enter" || key === " " || key === "ArrowRight")) onNext();
    if (key === "h") askForHelp();
  });

  const shownFen = trial ? after(fen, trial) : fen;
  const arrow = help === "move" && !trial && !done && !opponentsTurn ? next : null;
  const mateIn = Math.ceil((puzzle.moves.length - played.length) / 2);
  const showsMate = showMate && puzzle.themes.includes("mate") && !done;

  return (
    <Table
      board={{
        fen: shownFen,
        orientation: side,
        label: `Puzzle, you play ${side}`,
        lastMove: trial ?? played.at(-1) ?? null,
        movable: opponentsTurn || done || trial ? null : side,
        onMove: tryMove,
        hint: help === "piece" && !done && !opponentsTurn ? origin(next) : null,
        arrows: arrow ? [{ uci: arrow, tone: "best" }] : [],
        badge: arrow
          ? { square: target(arrow), emoji: describeMove(fen, arrow).emoji }
          : null,
      }}
    >
      {done ? (
        <Solved
          puzzle={puzzle}
          failed={failed}
          answered={answered}
          line={withNumbers(
            moves[1]?.before ?? fen,
            moves.slice(1).map(({ san }) => san),
          )}
          onNext={onNext}
        />
      ) : trial ? (
        <Sign
          tone="stop"
          emoji="❌"
          title={
            new Chess(fen).move({
              from: origin(trial),
              to: target(trial),
              promotion: trial[4] ?? "q",
            }).san
          }
          text="There is something better. Try again."
        />
      ) : arrow ? (
        <MoveSign fen={fen} uci={arrow} orientation={side} />
      ) : (
        <Sign
          title={side === "white" ? "White to move" : "Black to move"}
          text={
            failed
              ? "Keep looking. This puzzle has counted already."
              : "Find the best move."
          }
          distances={
            showsMate ? [{ label: "Checkmate", value: countMoves(mateIn) }] : []
          }
        >
          <button type="button" className="button" onClick={askForHelp}>
            {help === "none" ? "Hint" : "Show the move"}
          </button>
        </Sign>
      )}
      {children}
      <div className="row push-down">
        <button
          type="button"
          className="button"
          data-kind="quiet"
          onClick={() =>
            void backend.openUrl(`https://lichess.org/training/${puzzle.name}`)
          }
        >
          Puzzle on Lichess
        </button>
        {done && (
          <button
            type="button"
            className="button"
            data-kind="quiet"
            onClick={() => {
              go({
                name: "play",
                from: { line: { start: puzzle.startFen, moves: played }, side },
              });
            }}
          >
            Play on from here
          </button>
        )}
      </div>
    </Table>
  );
}

function Solved({
  puzzle,
  failed,
  answered,
  line,
  onNext,
}: {
  puzzle: Puzzle;
  failed: boolean;
  answered: Answered | null;
  line: string;
  onNext: () => void;
}) {
  const [theme] = tellingThemes(puzzle.themes);
  const lesson = theme && themeText(theme);
  return (
    <>
      <Sign
        tone={failed ? "warning" : "guide"}
        emoji={failed ? undefined : "✅"}
        title={failed ? "Solved with help" : "Solved"}
        text={lesson && `${lesson.name}: ${lesson.idea}`}
        distances={
          answered
            ? [
                {
                  label: "Your rating",
                  value: `${answered.rating} (${signed(answered.change)})`,
                },
              ]
            : []
        }
      >
        <button type="button" className="button" data-kind="main" onClick={onNext}>
          Next puzzle
        </button>
      </Sign>
      <p>
        <span className="notation">{line}</span>
      </p>
    </>
  );
}

export function signed(value: number): string {
  return value < 0 ? `−${-value}` : `+${value}`;
}

function after(fen: string, uci: string): string {
  const chess = new Chess(fen);
  play(chess, uci);
  return chess.fen();
}

function isMate(fen: string, uci: string): boolean {
  const chess = new Chess(fen);
  play(chess, uci);
  return chess.isCheckmate();
}
