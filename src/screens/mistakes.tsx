// Positions from the player's own games in which there was a much better move.

import { useEffect, useMemo, useState } from "react";

import { Chess } from "chess.js";

import { useApp } from "../lib/app.ts";
import { backend } from "../lib/backend.ts";
import { play, replay, START_FEN, target } from "../lib/chess.ts";
import { describeMove } from "../lib/describe.ts";
import { useKeys, useLoad } from "../lib/hooks.ts";
import { playMove, playSound } from "../lib/sound.ts";
import type { MistakeCard } from "../lib/types.ts";
import { isPoor, VERDICTS } from "../lib/verdicts.ts";
import { MoveSign } from "../parts/guide.tsx";
import { Sign } from "../parts/sign.tsx";
import { Table } from "../parts/table.tsx";

const MISTAKE_DELAY = 900;

async function nextMistake(): Promise<MistakeCard | null> {
  const card = await backend.nextDue("mistake");
  return card && backend.mistake(Number(card.subject));
}

export function Mistakes() {
  const { go } = useApp();
  const { data: card, error, loading, version, reload } = useLoad(nextMistake);
  if (error) return <p role="alert">{error}</p>;
  if (card) return <Position key={version} card={card} onNext={reload} />;
  if (loading) return null;
  return (
    <div className="page">
      <Sign
        title="No mistake is waiting"
        text="Review more games, and the worst moments turn into exercises."
      >
        <button
          type="button"
          className="button"
          data-kind="main"
          onClick={() => {
            go({ name: "games" });
          }}
        >
          My games
        </button>
      </Sign>
    </div>
  );
}

function Position({ card, onNext }: { card: MistakeCard; onNext: () => void }) {
  const { go } = useApp();
  const { game, moves, played } = card;
  const line = useMemo(() => ({ start: START_FEN, moves }), [moves]);
  const history = useMemo(() => replay(line), [line]);
  const fen = history.at(-1)?.after ?? START_FEN;
  const [trial, setTrial] = useState<{ uci: string; text: string } | null>(null);
  const [checking, setChecking] = useState<string | null>(null);
  const [failures, setFailures] = useState(0);
  const [solution, setSolution] = useState<string | null>(null);

  const last = history.at(-1);
  useEffect(() => {
    if (last) playMove(last.san);
  }, [last]);

  function finish(uci: string) {
    setSolution(uci);
    playSound("right");
    void backend.answerCard("mistake", String(card.id), failures === 0);
  }

  async function tryMove(uci: string) {
    if (uci === played.best) {
      finish(uci);
      return;
    }
    let text = "That is what you played in the game.";
    if (uci !== played.uci) {
      setChecking(uci);
      const judgement = await backend.judgeMove(line, uci).catch(() => null);
      setChecking(null);
      if (judgement && !isPoor(judgement.verdict)) {
        finish(uci);
        return;
      }
      text = judgement
        ? `${VERDICTS[judgement.verdict].name}. There is something better.`
        : "There is something better.";
    }
    setFailures(failures + 1);
    setTrial({ uci, text });
    playSound("wrong");
    setTimeout(() => {
      setTrial(null);
    }, MISTAKE_DELAY);
  }

  useKeys((key) => {
    if (solution && (key === "Enter" || key === " " || key === "ArrowRight")) onNext();
  });

  const onBoard = solution ?? trial?.uci ?? checking;
  // After two attempts it is better to see the move than to guess on.
  const shown = failures >= 2 && onBoard === null ? played.best : null;
  const verdict = VERDICTS[played.verdict];

  return (
    <Table
      board={{
        fen: onBoard ? play(new Chess(fen), onBoard).after : fen,
        orientation: game.side,
        label: `Your game against ${game.opponent}`,
        lastMove: onBoard ?? moves.at(-1) ?? null,
        movable: onBoard ? null : game.side,
        onMove: (uci) => void tryMove(uci),
        arrows: shown ? [{ uci: shown, tone: "best" }] : [],
        badge: shown
          ? { square: target(shown), emoji: describeMove(fen, shown).emoji }
          : null,
      }}
    >
      {solution ? (
        <Sign
          tone={failures === 0 ? "guide" : "warning"}
          emoji={failures === 0 ? "✅" : undefined}
          title={play(new Chess(fen), solution).san}
          text={
            solution === played.best && played.bestLine.length > 1
              ? `The best move. It goes on with ${played.bestLine.slice(1, 5).join(" ")}.`
              : "A good move."
          }
        >
          <button type="button" className="button" data-kind="main" onClick={onNext}>
            Next position
          </button>
        </Sign>
      ) : trial ? (
        <Sign
          tone="stop"
          emoji="❌"
          title={play(new Chess(fen), trial.uci).san}
          text={trial.text}
        />
      ) : shown ? (
        <MoveSign fen={fen} uci={shown} orientation={game.side} />
      ) : (
        <Sign
          tone="warning"
          emoji={verdict.emoji}
          title={`You played ${played.san}`}
          text={checking ? "Stockfish checks your move…" : "Find something better."}
        />
      )}
      <p>
        From your game against <strong>{game.opponent}</strong>
        {game.opening && `, ${game.opening}`}.
      </p>
      <div className="row push-down">
        <button
          type="button"
          className="button"
          onClick={() => {
            go({ name: "games", game: game.id });
          }}
        >
          Whole game
        </button>
      </div>
    </Table>
  );
}
