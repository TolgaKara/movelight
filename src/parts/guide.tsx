// The heart of Movelight: a sign that says which way to go, and matching arrows.

import { type ReactNode, useMemo } from "react";

import type { Arrow, Badge } from "../board/board.tsx";
import { other, target } from "../lib/chess.ts";
import { describeMove } from "../lib/describe.ts";
import { chancesFor, mateFor } from "../lib/score.ts";
import type { Advice, Side } from "../lib/types.ts";
import { Direction, type Distance, Sign } from "./sign.tsx";

/** Other moves are shown only if they are almost as good as the best one. */
const GOOD_ENOUGH = 6;

export interface Guidance {
  arrows: Arrow[];
  badge: Badge | null;
}

const NOTHING: Guidance = { arrows: [], badge: null };

export function useGuidance(fen: string, side: Side, advice: Advice | null): Guidance {
  // The engine reports many times a second, mostly without a change on the board.
  const best = advice?.choices[0];
  const shown = (advice?.choices ?? [])
    .filter(
      (choice) =>
        best &&
        chancesFor(best.score, side) - chancesFor(choice.score, side) <= GOOD_ENOUGH,
    )
    .map((choice) => choice.moves[0] ?? "")
    .join(" ");
  return useMemo(() => {
    const [first, ...others] = shown.split(" ").filter(Boolean);
    if (first === undefined) return NOTHING;
    return {
      arrows: [
        { uci: first, tone: "best" },
        ...others.map((uci): Arrow => ({ uci, tone: "other" })),
      ],
      badge: { square: target(first), emoji: describeMove(fen, first).emoji },
    };
  }, [fen, shown]);
}

/** Shows one move and what it is good for. */
export function MoveSign({
  fen,
  uci,
  orientation,
  children,
}: {
  fen: string;
  uci: string;
  orientation: Side;
  children?: ReactNode;
}) {
  const { emoji, san, text } = describeMove(fen, uci);
  return (
    <Sign
      glyph={<Direction uci={uci} orientation={orientation} />}
      emoji={emoji}
      title={san}
      text={text}
    >
      {children}
    </Sign>
  );
}

export function GuideSign({
  fen,
  side,
  orientation,
  advice,
  shared = false,
  children,
}: {
  fen: string;
  /** The player's colour, who is to move. */
  side: Side;
  orientation: Side;
  advice: Advice;
  /** Two people look at the sign, so it has to say which one of them it means. */
  shared?: boolean;
  children?: ReactNode;
}) {
  const best = advice.choices[0];
  const uci = best?.moves[0];
  if (!best || uci === undefined) return null;
  const { emoji, san, text } = describeMove(fen, uci, best.san);
  const threat = mateFor(best.score, other(side));
  return (
    <Sign
      tone={threat === null ? "guide" : "warning"}
      glyph={<Direction uci={uci} orientation={orientation} />}
      emoji={emoji}
      title={san}
      text={threat === null ? text : `Holds out the longest. ${text}`}
      distances={distances(advice, side, shared)}
    >
      {children}
    </Sign>
  );
}

/** How far it is to checkmate, and what the player can hope for until then. */
export function distances(advice: Advice, side: Side, shared = false): Distance[] {
  const score = advice.choices[0]?.score;
  if (!score) return [];
  const name = side === "white" ? "White" : "Black";
  const own = mateFor(score, side);
  const threat = mateFor(score, other(side));
  if (threat !== null) {
    return [
      { label: `Checkmate against ${shared ? name : "you"}`, value: moves(threat) },
    ];
  }
  return [
    { label: "Checkmate", value: own === null ? "not in sight" : moves(own) },
    {
      label: shared ? `Chances for ${name}` : "Your chances",
      value: `${Math.round(chancesFor(score, side))} %`,
    },
  ];
}

export function moves(count: number): string {
  return count === 1 ? "1 move" : `${count} moves`;
}
