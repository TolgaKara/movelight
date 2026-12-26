import { useCallback, useEffect, useMemo, useState } from "react";

import type { Arrow } from "../board/board.tsx";
import { useApp } from "../lib/app.ts";
import { backend, listen, messageOf } from "../lib/backend.ts";
import { fenAt, moveNumber, other, replay, START_FEN } from "../lib/chess.ts";
import { useKeys, useLoad } from "../lib/hooks.ts";
import { playMove } from "../lib/sound.ts";
import type {
  GameRecord,
  Performance,
  Review,
  ReviewProgress,
  Verdict,
} from "../lib/types.ts";
import { isPoor, VERDICTS } from "../lib/verdicts.ts";
import { EvalGraph } from "../parts/eval-graph.tsx";
import { Scoresheet } from "../parts/scoresheet.tsx";
import { Sign, type Tone } from "../parts/sign.tsx";
import { Table } from "../parts/table.tsx";
import { RESULT_NAMES, SITE_NAMES } from "./games.tsx";

const TONES: Record<Verdict, Tone> = {
  book: "info",
  best: "guide",
  good: "guide",
  inaccuracy: "warning",
  mistake: "stop",
  blunder: "stop",
};

export function GameReview({ id, onLeave }: { id: number; onLeave: () => void }) {
  const load = useCallback(() => backend.game(id), [id]);
  const { data: game, error } = useLoad(load);
  if (error) return <p role="alert">{error}</p>;
  return game && <Reviewed game={game} onLeave={onLeave} />;
}

function Reviewed({ game, onLeave }: { game: GameRecord; onLeave: () => void }) {
  const { go } = useApp();
  const { summary } = game;
  const [review, setReview] = useState<Review | null>(game.review);
  const [progress, setProgress] = useState<ReviewProgress | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [ply, setPly] = useState(0);

  useEffect(() => {
    if (game.review) return;
    let wanted = true;
    const stop = listen("review", (news) => {
      if (news.game === summary.id) setProgress(news);
    });
    backend.reviewGame(summary.id).then(
      (result) => {
        if (wanted) setReview(result);
      },
      (reason: unknown) => {
        if (wanted) setError(messageOf(reason));
      },
    );
    return () => {
      wanted = false;
      stop();
    };
  }, [game, summary.id]);

  const moves = useMemo(
    () => replay({ start: START_FEN, moves: game.moves }),
    [game.moves],
  );
  const sans = useMemo(() => moves.map(({ san }) => san), [moves]);
  const labels = useMemo(
    () => moves.map(({ before, san }) => `${moveNumber(before)} ${san}`),
    [moves],
  );
  const chances = useMemo(
    () =>
      review && [review.startChances, ...review.moves.map((move) => move.whiteChances)],
    [review],
  );
  const verdicts = useMemo(
    () => new Map(review?.moves.map(({ verdict }, index) => [index + 1, verdict])),
    [review],
  );
  const look = useCallback(
    (next: number) => {
      const target = Math.max(0, Math.min(moves.length, next));
      setPly(target);
      const move = moves[target - 1];
      if (move) playMove(move.san);
    },
    [moves],
  );

  /** The player's next move that cost something, starting again at the end. */
  function nextMistake() {
    const own = [...verdicts].filter(
      ([at, verdict]) =>
        isPoor(verdict) && at % 2 === (summary.side === "white" ? 1 : 0),
    );
    const [at] = own.find(([candidate]) => candidate > ply) ?? own[0] ?? [];
    if (at !== undefined) look(at);
  }

  useKeys((key) => {
    if (key === "ArrowLeft") look(ply - 1);
    if (key === "ArrowRight") look(ply + 1);
    if (key === "ArrowUp") look(0);
    if (key === "ArrowDown") look(moves.length);
    if (key === "n") nextMistake();
  });

  const played = review?.moves[ply - 1];
  const better = played && isPoor(played.verdict) ? played.best : null;
  const arrows = useMemo<Arrow[]>(
    () => (better ? [{ uci: better, tone: "best" }] : []),
    [better],
  );
  const own = review?.[summary.side] ?? null;
  const theirs = review?.[other(summary.side)] ?? null;
  const hasMistakes =
    own !== null && own.inaccuracies + own.mistakes + own.blunders > 0;

  return (
    <Table
      score={played?.score ?? null}
      board={{
        fen: fenAt(START_FEN, moves, ply),
        orientation: summary.side,
        label: `Game against ${summary.opponent}`,
        lastMove: game.moves[ply - 1] ?? null,
        arrows,
      }}
    >
      {error ? (
        <Sign tone="stop" title="No review" text={error} />
      ) : !review ? (
        <Sign
          title="Stockfish looks at your game"
          text={
            progress
              ? `${progress.done} of ${progress.total} positions`
              : "This takes a few seconds."
          }
        />
      ) : played ? (
        <Sign
          tone={TONES[played.verdict]}
          emoji={VERDICTS[played.verdict].emoji}
          title={labels[ply - 1]}
          text={
            better
              ? `${VERDICTS[played.verdict].name}. Better was ${played.bestLine.slice(0, 4).join(" ")}.`
              : `${VERDICTS[played.verdict].name}.`
          }
        />
      ) : (
        <Sign
          title={`${RESULT_NAMES[summary.result]} against ${summary.opponent}`}
          text={summary.opening}
        >
          {hasMistakes && (
            <button
              type="button"
              className="button"
              data-kind="main"
              onClick={nextMistake}
            >
              To my first mistake
            </button>
          )}
        </Sign>
      )}
      {chances && (
        <EvalGraph
          chances={chances}
          labels={labels}
          verdicts={verdicts}
          ply={ply}
          onSelect={look}
        />
      )}
      {own && theirs && (
        <table className="table-list">
          <thead>
            <tr>
              <th />
              <th className="number">Accuracy</th>
              <th className="number">
                <span role="img" aria-label="Inaccuracies">
                  {VERDICTS.inaccuracy.emoji}
                </span>
              </th>
              <th className="number">
                <span role="img" aria-label="Mistakes">
                  {VERDICTS.mistake.emoji}
                </span>
              </th>
              <th className="number">
                <span role="img" aria-label="Blunders">
                  {VERDICTS.blunder.emoji}
                </span>
              </th>
            </tr>
          </thead>
          <tbody>
            <Account name="You" performance={own} />
            <Account name={summary.opponent} performance={theirs} />
          </tbody>
        </table>
      )}
      <Scoresheet
        start={START_FEN}
        sans={sans}
        ply={ply}
        onSelect={look}
        verdicts={verdicts}
      />
      <div className="row">
        {hasMistakes && (
          <button type="button" className="button" onClick={nextMistake}>
            Next mistake
          </button>
        )}
        <button
          type="button"
          className="button"
          onClick={() => {
            const line = { start: START_FEN, moves: game.moves.slice(0, ply) };
            go({ name: "play", from: { line, side: summary.side } });
          }}
        >
          Play from here
        </button>
        <button type="button" className="button" onClick={onLeave}>
          All games
        </button>
        <button
          type="button"
          className="button"
          data-kind="quiet"
          onClick={() => void backend.openUrl(summary.url)}
        >
          On {SITE_NAMES[summary.site]}
        </button>
      </div>
    </Table>
  );
}

function Account({ name, performance }: { name: string; performance: Performance }) {
  const { accuracy, inaccuracies, mistakes, blunders } = performance;
  return (
    <tr>
      <td>{name}</td>
      <td className="number">
        {accuracy === null ? "–" : `${Math.round(accuracy)} %`}
      </td>
      <td className="number">{inaccuracies}</td>
      <td className="number">{mistakes}</td>
      <td className="number">{blunders}</td>
    </tr>
  );
}
