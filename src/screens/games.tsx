import "./games.css";

import { type SubmitEvent, useCallback, useEffect, useState } from "react";

import { useApp } from "../lib/app.ts";
import { backend, listen, messageOf } from "../lib/backend.ts";
import { useLoad } from "../lib/hooks.ts";
import type {
  GameFilter,
  GameResult,
  GameSummary,
  ImportProgress,
  Side,
  Site,
  Speed,
} from "../lib/types.ts";
import { ResultBar, ResultLegend } from "../parts/result-bar.tsx";
import { Segments } from "../parts/segments.tsx";
import { GameReview } from "./game-review.tsx";
import { Mistakes } from "./mistakes.tsx";

const PAGE_SIZE = 40;
const REVIEW_BATCH = 10;

export const SITE_NAMES: Record<Site, string> = {
  lichess: "Lichess",
  chesscom: "Chess.com",
};
const SPEEDS: Record<Speed, string> = {
  bullet: "Bullet",
  blitz: "Blitz",
  rapid: "Rapid",
  classical: "Classical",
  correspondence: "Correspondence",
};
export const RESULT_NAMES: Record<GameResult, string> = {
  win: "Won",
  draw: "Draw",
  loss: "Lost",
};
const DATE = new Intl.DateTimeFormat("en", {
  day: "numeric",
  month: "short",
  year: "numeric",
});

export function Games({
  game: first,
  mistakes = false,
}: {
  game?: number | undefined;
  mistakes?: boolean | undefined;
}) {
  const [open, setOpen] = useState<number | null>(first ?? null);
  if (mistakes) return <Mistakes />;
  if (open !== null) {
    return (
      <GameReview
        key={open}
        id={open}
        onLeave={() => {
          setOpen(null);
        }}
      />
    );
  }
  return <Library onOpen={setOpen} />;
}

function Library({ onOpen }: { onOpen: (id: number) => void }) {
  const [filter, setFilter] = useState<GameFilter>({
    speed: null,
    side: null,
    result: null,
    skip: 0,
    take: PAGE_SIZE,
  });
  const load = useCallback(() => backend.games(filter), [filter]);
  const { data: games, error, reload } = useLoad(load);
  const { data: progress, reload: reloadProgress } = useLoad(backend.progress);
  const changed = useCallback(() => {
    reload();
    reloadProgress();
  }, [reload, reloadProgress]);
  const change = (part: Partial<GameFilter>) => {
    setFilter({ ...filter, skip: 0, take: PAGE_SIZE, ...part });
  };
  const count = progress?.games ?? 0;

  return (
    <div className="page">
      <h1>My games</h1>
      <Import onImported={changed} />
      {error && <p role="alert">{error}</p>}
      {count > 0 && (
        <>
          <ReviewAll waiting={progress?.gamesToReview ?? 0} onReviewed={changed} />
          <section className="stack">
            <div className="row">
              <Filter
                label="Speed"
                value={filter.speed}
                options={SPEEDS}
                onChange={(speed) => {
                  change({ speed });
                }}
              />
              <Filter
                label="Colour"
                value={filter.side}
                options={
                  { white: "White", black: "Black" } satisfies Record<Side, string>
                }
                onChange={(side) => {
                  change({ side });
                }}
              />
              <Filter
                label="Result"
                value={filter.result}
                options={RESULT_NAMES}
                onChange={(result) => {
                  change({ result });
                }}
              />
            </div>
            <GameTable games={games ?? []} onOpen={onOpen} />
            {games?.length === filter.take && (
              <div className="row">
                <button
                  type="button"
                  className="button"
                  onClick={() => {
                    change({ take: filter.take + PAGE_SIZE });
                  }}
                >
                  Show more games
                </button>
              </div>
            )}
          </section>
          <OpeningTable key={count} />
        </>
      )}
    </div>
  );
}

function Import({ onImported }: { onImported: () => void }) {
  const { settings, update } = useApp();
  const [site, setSite] = useState<Site>(
    settings.chesscomName && !settings.lichessName ? "chesscom" : "lichess",
  );
  const [names, setNames] = useState<Record<Site, string>>({
    lichess: settings.lichessName,
    chesscom: settings.chesscomName,
  });
  const [limit, setLimit] = useState(100);
  const [state, setState] = useState<
    | { kind: "idle" }
    | { kind: "running"; progress: ImportProgress }
    | { kind: "done"; added: number }
    | { kind: "failed"; message: string }
  >({ kind: "idle" });

  useEffect(
    () =>
      listen("import", (progress) => {
        setState((old) =>
          old.kind === "running" ? { kind: "running", progress } : old,
        );
      }),
    [],
  );

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    const player = names[site].trim();
    if (!player) return;
    update(site === "lichess" ? { lichessName: player } : { chesscomName: player });
    setState({ kind: "running", progress: { received: 0, added: 0 } });
    try {
      const added = await backend.importGames(site, player, limit);
      setState({ kind: "done", added });
    } catch (error) {
      setState({ kind: "failed", message: messageOf(error) });
    }
    onImported();
  }

  return (
    <form className="import" onSubmit={(event) => void submit(event)}>
      <Segments
        label="Import finished games from"
        value={site}
        onChange={setSite}
        options={[
          { value: "lichess", label: "Lichess" },
          { value: "chesscom", label: "Chess.com" },
        ]}
      />
      <label className="stack tight">
        <strong>Your user name</strong>
        <input
          className="field"
          autoComplete="off"
          autoCapitalize="off"
          spellCheck={false}
          value={names[site]}
          onChange={(event) => {
            setNames({ ...names, [site]: event.target.value });
          }}
        />
      </label>
      <label className="stack tight">
        <strong>Newest games</strong>
        <select
          className="field"
          value={limit}
          onChange={(event) => {
            setLimit(Number(event.target.value));
          }}
        >
          {[50, 100, 300, 1000].map((count) => (
            <option key={count} value={count}>
              {count.toLocaleString("en")}
            </option>
          ))}
        </select>
      </label>
      <button
        type="submit"
        className="button"
        data-kind="main"
        disabled={state.kind === "running" || !names[site].trim()}
      >
        Import games
      </button>
      <p className="soft" role="status">
        {state.kind === "running" && `${state.progress.received} games fetched…`}
        {state.kind === "done" &&
          (state.added === 0
            ? "No new games."
            : state.added === 1
              ? "1 new game."
              : `${state.added} new games.`)}
        {state.kind === "failed" && state.message}
      </p>
    </form>
  );
}

function ReviewAll({
  waiting,
  onReviewed,
}: {
  waiting: number;
  onReviewed: () => void;
}) {
  const [running, setRunning] = useState(false);
  const [done, setDone] = useState({ games: 0, of: 0 });
  const [error, setError] = useState<string | null>(null);
  if (waiting === 0 && !running) return null;

  async function review() {
    setRunning(true);
    setError(null);
    try {
      const ids = await backend.unreviewedGames(REVIEW_BATCH);
      for (const [index, id] of ids.entries()) {
        setDone({ games: index, of: ids.length });
        await backend.reviewGame(id);
      }
    } catch (reason) {
      setError(messageOf(reason));
    }
    setRunning(false);
    onReviewed();
  }

  return (
    <div className="row">
      <button
        type="button"
        className="button"
        disabled={running}
        onClick={() => void review()}
      >
        {waiting === 1
          ? "Review the last game"
          : `Review the next ${Math.min(waiting, REVIEW_BATCH)} games`}
      </button>
      <p className="soft" role="status">
        {running
          ? `Stockfish looks at game ${done.games + 1} of ${done.of}…`
          : (error ??
            `${waiting} ${waiting === 1 ? "game" : "games"} without a review.`)}
      </p>
    </div>
  );
}

function Filter<Value extends string>({
  label,
  value,
  options,
  onChange,
}: {
  label: string;
  value: Value | null;
  options: Record<Value, string>;
  onChange: (value: Value | null) => void;
}) {
  return (
    <select
      className="field"
      aria-label={label}
      value={value ?? ""}
      onChange={(event) => {
        onChange(event.target.value === "" ? null : (event.target.value as Value));
      }}
    >
      <option value="">{label}: all</option>
      {Object.entries<string>(options).map(([key, name]) => (
        <option key={key} value={key}>
          {name}
        </option>
      ))}
    </select>
  );
}

function GameTable({
  games,
  onOpen,
}: {
  games: readonly GameSummary[];
  onOpen: (id: number) => void;
}) {
  if (games.length === 0) return <p className="soft">No game fits these filters.</p>;
  return (
    <table className="table-list">
      <thead>
        <tr>
          <th>Date</th>
          <th>Opponent</th>
          <th>Result</th>
          <th>Opening</th>
          <th>Speed</th>
          <th className="number">Accuracy</th>
        </tr>
      </thead>
      <tbody>
        {games.map((game) => (
          <tr
            key={game.id}
            onClick={() => {
              onOpen(game.id);
            }}
          >
            <td className="soft number">{DATE.format(game.playedAt * 1000)}</td>
            <td>
              <button type="button">
                {game.opponent}
                {game.opponentRating !== null && (
                  <span className="soft"> {game.opponentRating}</span>
                )}
              </button>
            </td>
            <td>
              <span className="result" data-result={game.result}>
                {RESULT_NAMES[game.result]}
              </span>{" "}
              <span className="soft">
                as {game.side === "white" ? "White" : "Black"}
              </span>
            </td>
            <td>{game.opening}</td>
            <td className="soft">{SPEEDS[game.speed]}</td>
            <td className="number">
              {game.accuracy === null ? (
                <span className="soft">{game.reviewed ? "–" : "not reviewed"}</span>
              ) : (
                `${Math.round(game.accuracy)} %`
              )}
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function OpeningTable() {
  const { data: openings } = useLoad(backend.openingResults);
  const known = openings?.filter(({ opening }) => opening) ?? [];
  if (known.length === 0) return null;
  return (
    <section className="stack">
      <div className="row spread">
        <h2>Openings you play</h2>
        <ResultLegend
          parts={[
            { name: "Won", kind: "win" },
            { name: "Draw", kind: "draw" },
            { name: "Lost", kind: "loss" },
          ]}
        />
      </div>
      <table className="table-list">
        <thead>
          <tr>
            <th>Opening</th>
            <th>Colour</th>
            <th className="number">Games</th>
            <th className="number">Points</th>
            <th>Results</th>
          </tr>
        </thead>
        <tbody>
          {known.slice(0, 12).map(({ opening, side, games, wins, draws, losses }) => (
            <tr key={opening + side}>
              <td>{opening}</td>
              <td className="soft">{side === "white" ? "White" : "Black"}</td>
              <td className="number">{games}</td>
              <td className="number">
                {Math.round(((wins + draws / 2) / games) * 100)} %
              </td>
              <td className="table-list-bar">
                <ResultBar
                  parts={[
                    { name: "Won", count: wins, kind: "win" },
                    { name: "Draw", count: draws, kind: "draw" },
                    { name: "Lost", count: losses, kind: "loss" },
                  ]}
                />
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}
