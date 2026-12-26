// Learning an opening by heart: first with arrows, then from memory.

import { type ReactNode, useEffect, useMemo, useState } from "react";

import { Chess } from "chess.js";

import { useApp } from "../lib/app.ts";
import { backend } from "../lib/backend.ts";
import { play, replay, START_FEN, target } from "../lib/chess.ts";
import { describeMove } from "../lib/describe.ts";
import { useKeys, useLoad } from "../lib/hooks.ts";
import { playMove, playSound } from "../lib/sound.ts";
import type { Side } from "../lib/types.ts";
import { MoveSign } from "../parts/guide.tsx";
import { Scoresheet } from "../parts/scoresheet.tsx";
import { Segments } from "../parts/segments.tsx";
import { Sign } from "../parts/sign.tsx";
import { Table } from "../parts/table.tsx";
export interface Course {
  name: string;
  moves: readonly string[];
  /** The player's colour. */
  side: Side;
}

type Phase = "learning" | "ready" | "testing" | "done";

const REPLY_DELAY = 500;
const MISTAKE_DELAY = 800;

export function Practice({ course, onLeave }: { course: Course; onLeave: () => void }) {
  const [side, setSide] = useState(course.side);
  return (
    <Lesson key={side} course={{ ...course, side }} first="learning">
      <Segments
        label="Your colour"
        value={side}
        onChange={setSide}
        options={[
          { value: "white", label: "White" },
          { value: "black", label: "Black" },
        ]}
      />
      <div className="row">
        <button type="button" className="button" onClick={onLeave}>
          Back to the opening
        </button>
      </div>
    </Lesson>
  );
}

/** Asks for the openings that are due, one after another. */
export function Repetition() {
  const { go } = useApp();
  const { data: course, error, loading, version, reload } = useLoad(nextCourse);
  if (error) return <Sign tone="stop" title="No opening" text={error} />;
  if (!course) {
    if (loading) return null;
    return (
      <div className="page">
        <Sign tone="info" title="All repeated" text="No opening is due today.">
          <button
            type="button"
            className="button"
            data-kind="main"
            onClick={() => {
              go({ name: "openings" });
            }}
          >
            Learn a new opening
          </button>
        </Sign>
      </div>
    );
  }
  return <Lesson key={version} course={course} first="testing" onNext={reload} />;
}

async function nextCourse(): Promise<Course | null> {
  const card = await backend.nextDue("opening");
  if (!card) return null;
  const [side, ...moves] = card.subject.split(" ");
  const { opening } = await backend.bookPage(moves);
  return {
    name: opening?.name ?? "Your line",
    moves,
    side: side === "black" ? "black" : "white",
  };
}

function Lesson({
  course: { name, moves, side },
  first,
  onNext,
  children,
}: {
  course: Course;
  first: Phase;
  onNext?: () => void;
  children?: ReactNode;
}) {
  const [phase, setPhase] = useState<Phase>(first);
  const [ply, setPly] = useState(0);
  const [trial, setTrial] = useState<string | null>(null);
  /** The number of the move that was shown because it was forgotten. */
  const [shown, setShown] = useState<number | null>(null);
  const [slips, setSlips] = useState(0);

  const all = useMemo(() => replay({ start: START_FEN, moves }), [moves]);
  const sans = useMemo(() => all.slice(0, ply).map(({ san }) => san), [all, ply]);
  // The line ends with a move of the player.
  const length =
    (moves.length + (side === "white" ? 1 : 0)) % 2 === 0
      ? moves.length
      : moves.length - 1;
  const fen = all[ply - 1]?.after ?? START_FEN;
  const running = phase === "learning" || phase === "testing";
  const yourTurn = running && ply < length && ply % 2 === (side === "white" ? 0 : 1);
  const next = moves[ply];
  const showing =
    yourTurn && next !== undefined && (phase === "learning" || shown === ply);

  useEffect(() => {
    if (!running || yourTurn || ply >= length) return;
    const timer = setTimeout(() => {
      setPly(ply + 1);
    }, REPLY_DELAY);
    return () => {
      clearTimeout(timer);
    };
  }, [running, yourTurn, ply, length]);

  const last = all[ply - 1];
  useEffect(() => {
    if (last) playMove(last.san);
  }, [last]);

  function tryMove(uci: string) {
    if (uci !== next) {
      setTrial(uci);
      playSound("wrong");
      setTimeout(() => {
        setTrial(null);
      }, MISTAKE_DELAY);
      if (phase === "testing" && shown !== ply) {
        setShown(ply);
        setSlips(slips + 1);
      }
      return;
    }
    setPly(ply + 1);
    if (ply + 1 < length) return;
    if (phase === "learning") {
      setPhase("ready");
    } else {
      setPhase("done");
      playSound(slips === 0 ? "right" : "move");
      const subject = [side, ...moves].join(" ");
      void backend.answerCard("opening", subject, slips === 0);
    }
  }

  function test() {
    setPhase("testing");
    setPly(0);
    setShown(null);
    setSlips(0);
  }

  useKeys((key) => {
    if (key !== "Enter") return;
    if (phase === "ready") test();
    if (phase === "done") (onNext ?? test)();
  });

  return (
    <Table
      board={{
        fen: trial ? after(fen, trial) : fen,
        orientation: side,
        label: `${name}, you play ${side}`,
        lastMove: trial ?? moves[ply - 1] ?? null,
        movable: yourTurn && !trial ? side : null,
        onMove: tryMove,
        arrows: showing && !trial ? [{ uci: next, tone: "best" }] : [],
        badge:
          showing && !trial
            ? { square: target(next), emoji: describeMove(fen, next).emoji }
            : null,
      }}
    >
      {phase === "ready" ? (
        <Sign title="Now from memory" text="The same moves once more, without arrows.">
          <button type="button" className="button" data-kind="main" onClick={test}>
            Start
          </button>
        </Sign>
      ) : phase === "done" ? (
        <Sign
          tone={slips === 0 ? "guide" : "warning"}
          emoji={slips === 0 ? "✅" : undefined}
          title={
            slips === 0 ? "No mistake" : slips === 1 ? "One slip" : `${slips} slips`
          }
          text={
            slips === 0
              ? "Movelight asks again in a few days, when it starts to fade."
              : "Movelight asks again tomorrow."
          }
        >
          <button
            type="button"
            className="button"
            data-kind="main"
            onClick={onNext ?? test}
          >
            {onNext ? "Next opening" : "Once more"}
          </button>
        </Sign>
      ) : trial ? (
        <Sign
          tone="stop"
          emoji="❌"
          title={play(new Chess(fen), trial).san}
          text="That is not part of this line."
        />
      ) : showing ? (
        <MoveSign fen={fen} uci={next} orientation={side} />
      ) : (
        <Sign
          title={yourTurn ? "Your move" : name}
          text={yourTurn ? "How does the line continue?" : "The opponent moves."}
        />
      )}
      <h2>{name}</h2>
      <Scoresheet
        start={START_FEN}
        sans={sans}
        ply={ply}
        onSelect={() => {
          // Looking back would give the answer away.
        }}
      />
      {children}
    </Table>
  );
}

function after(fen: string, uci: string): string {
  return play(new Chess(fen), uci).after;
}
