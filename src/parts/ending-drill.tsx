import { useEffect, useMemo, useState } from "react";

import { backend, messageOf } from "../lib/backend.ts";
import { endingOf, type Line, replay } from "../lib/chess.ts";
import { useCoach, useKeys } from "../lib/hooks.ts";
import { mateFor } from "../lib/score.ts";
import { playMove } from "../lib/sound.ts";
import type { Ending } from "../lib/types.ts";
import { GuideSign, moves as countMoves, useGuidance } from "./guide.tsx";
import { Scoresheet } from "./scoresheet.tsx";
import { Sign } from "./sign.tsx";
import { Table } from "./table.tsx";

/** The opponent always defends as well as possible. */
const FULL_STRENGTH = 12;
const REPLY_DELAY = 350;

export const ENDINGS: Record<Ending, { name: string; way: string; example: string }> = {
  twoRooks: {
    name: "Two rooks",
    way: "One rook guards a rank, the other one takes the next. Step by step the king runs out of ranks.",
    example: "8/8/8/4k3/8/8/8/RR4K1 w - - 0 1",
  },
  queen: {
    name: "Queen",
    way: "Stay a knight's move away from the king and push it to the edge. Then bring your own king, and beware of stalemate.",
    example: "8/8/8/4k3/8/8/8/3Q2K1 w - - 0 1",
  },
  rook: {
    name: "Rook",
    way: "The rook draws a box around the king. Make the box smaller whenever the kings face each other.",
    example: "8/8/8/4k3/8/8/8/R5K1 w - - 0 1",
  },
  twoBishops: {
    name: "Two bishops",
    way: "Side by side the bishops build a wall. Drive the king into a corner and keep your own king close.",
    example: "8/8/8/4k3/8/8/8/2B2BK1 w - - 0 1",
  },
  bishopAndKnight: {
    name: "Bishop and knight",
    way: "The hardest one. Mate works only in a corner that has the colour of your bishop.",
    example: "8/8/8/4k3/8/8/8/1N3BK1 w - - 0 1",
  },
};

const DRAWS = {
  stalemate: "Stalemate: the king is not in check but has no move.",
  material: "A piece was lost, and the rest cannot give mate.",
  repetition: "The same position came up for the third time.",
  fiftyMoves: "Fifty moves went by without mate.",
};

export function EndingDrill({
  ending,
  onLeave,
}: {
  ending: Ending;
  onLeave: () => void;
}) {
  const [round, setRound] = useState<{ line: Line | null; count: number }>({
    line: null,
    count: 0,
  });
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let wanted = true;
    backend.startEnding(ending).then(
      (start) => {
        if (wanted)
          setRound(({ count }) => ({ line: { start, moves: [] }, count: count + 1 }));
      },
      (reason: unknown) => {
        if (wanted) setError(messageOf(reason));
      },
    );
    return () => {
      wanted = false;
    };
  }, [ending]);
  if (error) return <Sign tone="stop" title="No position" text={error} />;
  if (!round.line) return null;
  return (
    <Round
      key={round.count}
      ending={ending}
      first={round.line}
      onLeave={onLeave}
      onAgain={(start) => {
        setRound(({ count }) => ({ line: { start, moves: [] }, count: count + 1 }));
      }}
    />
  );
}

function Round({
  ending,
  first,
  onAgain,
  onLeave,
}: {
  ending: Ending;
  first: Line;
  onAgain: (start: string) => void;
  onLeave: () => void;
}) {
  const [line, setLine] = useState(first);
  const [helping, setHelping] = useState<Line | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const moves = useMemo(() => replay(line), [line]);
  const sans = useMemo(() => moves.map(({ san }) => san), [moves]);
  const end = useMemo(() => endingOf(line), [line]);
  const fen = moves.at(-1)?.after ?? line.start;
  const own = Math.ceil(moves.length / 2);
  const yourTurn = moves.length % 2 === 0 && !end;
  const { advice, error } = useCoach(yourTurn ? line : null, 1);
  const visible = helping === line ? advice : null;
  const guidance = useGuidance(fen, "white", visible);
  const { name, way } = ENDINGS[ending];

  const last = moves.at(-1);
  useEffect(() => {
    if (last) playMove(last.san);
  }, [last]);

  async function move(uci: string) {
    const played = { ...line, moves: [...line.moves, uci] };
    setLine(played);
    const result = endingOf(played);
    if (result) {
      const won = result.kind === "checkmate";
      await backend.finishEnding(ending, won, Math.ceil(played.moves.length / 2));
      return;
    }
    const [reply] = await Promise.all([
      backend.opponentMove(played, FULL_STRENGTH),
      new Promise((resolve) => setTimeout(resolve, REPLY_DELAY)),
    ]);
    const answered = { ...played, moves: [...played.moves, reply] };
    setLine(answered);
    if (endingOf(answered)) await backend.finishEnding(ending, false, own + 1);
  }

  async function again() {
    onAgain(await backend.startEnding(ending));
  }

  function attempt(action: Promise<void>) {
    setProblem(null);
    action.catch((reason: unknown) => {
      setProblem(messageOf(reason));
    });
  }

  useKeys((key) => {
    if (key === "h" && yourTurn) setHelping(line);
    if (key === "Enter" && end) attempt(again());
  });

  const score = advice?.choices[0]?.score;
  const mate = score ? mateFor(score, "white") : null;
  const distances = [
    { label: "Checkmate", value: mate === null ? "counting…" : countMoves(mate) },
    { label: "Your moves so far", value: String(own) },
  ];

  return (
    <Table
      board={{
        fen,
        orientation: "white",
        label: `${name} against the bare king`,
        lastMove: line.moves.at(-1) ?? null,
        movable: yourTurn ? "white" : null,
        onMove: (uci) => {
          attempt(move(uci));
        },
        arrows: guidance.arrows,
        badge: guidance.badge,
      }}
    >
      {problem && <p role="alert">{problem}</p>}
      {end?.kind === "checkmate" ? (
        <Sign emoji="🏁" title="Checkmate" text={`You needed ${countMoves(own)}.`}>
          <button
            type="button"
            className="button"
            data-kind="main"
            onClick={() => {
              attempt(again());
            }}
          >
            Again
          </button>
        </Sign>
      ) : end ? (
        <Sign tone="stop" title="Only a draw" text={DRAWS[end.kind]}>
          <button
            type="button"
            className="button"
            data-kind="main"
            onClick={() => {
              attempt(again());
            }}
          >
            Try again
          </button>
        </Sign>
      ) : visible ? (
        <GuideSign fen={fen} side="white" orientation="white" advice={visible} />
      ) : (
        <Sign title={name} text={error ?? way} distances={distances}>
          <button
            type="button"
            className="button"
            disabled={!yourTurn}
            onClick={() => {
              setHelping(line);
            }}
          >
            Show the move
          </button>
        </Sign>
      )}
      <Scoresheet
        start={line.start}
        sans={sans}
        ply={sans.length}
        onSelect={() => {
          // There is no way back in this exercise.
        }}
      />
      <div className="row">
        <button type="button" className="button" onClick={onLeave}>
          All checkmates
        </button>
      </div>
    </Table>
  );
}
