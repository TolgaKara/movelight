import "./openings.css";

import { useCallback, useEffect, useMemo, useState } from "react";

import { useApp } from "../lib/app.ts";
import { backend, messageOf } from "../lib/backend.ts";
import { fenAt, replay, sideToMove, START_FEN, withNumbers } from "../lib/chess.ts";
import { useKeys, useLoad } from "../lib/hooks.ts";
import { playMove } from "../lib/sound.ts";
import type { BookPage, MasterGame, Outcome, Reply, Side } from "../lib/types.ts";
import { ResultBar, ResultLegend } from "../parts/result-bar.tsx";
import { Scoresheet } from "../parts/scoresheet.tsx";
import { Sign } from "../parts/sign.tsx";
import { Table } from "../parts/table.tsx";
import { type Course, Practice, Repetition } from "./practice.tsx";

interface Path {
  moves: readonly string[];
  ply: number;
  /** Set while the moves are those of a master game. */
  game: MasterGame | null;
}

const RESULTS: Record<Outcome, string> = { white: "1–0", draw: "½–½", black: "0–1" };
/** Moves are added to a short opening until a practice line has this length. */
const COURSE_LENGTH = 12;
/** The collection follows every game for eighteen moves by each side. */
const BOOK_PLIES = 36;
/** What fewer games than this do is no longer theory. */
const COURSE_GAMES = 20;

export function Openings({
  opening,
  repeat = false,
}: {
  opening?: number | undefined;
  repeat?: boolean | undefined;
}) {
  const [path, setPath] = useState<Path>({ moves: [], ply: 0, game: null });
  const [course, setCourse] = useState<Course | null>(null);
  const [error, setError] = useState<string | null>(null);

  const open = useCallback((load: Promise<Path>) => {
    load.then(
      (next) => {
        setPath(next);
        setError(null);
      },
      (reason: unknown) => {
        setError(messageOf(reason));
      },
    );
  }, []);
  useEffect(() => {
    if (opening !== undefined) open(openOpening(opening));
  }, [opening, open]);

  if (repeat) return <Repetition />;
  if (course) {
    return (
      <Practice
        course={course}
        onLeave={() => {
          setCourse(null);
        }}
      />
    );
  }
  return (
    <Explorer
      path={path}
      error={error}
      onPath={setPath}
      onOpen={open}
      onPractise={(moves, side) => {
        makeCourse(moves, side).then(setCourse, (reason: unknown) => {
          setError(messageOf(reason));
        });
      }}
    />
  );
}

async function openOpening(id: number): Promise<Path> {
  const { moves } = await backend.openingLine(id);
  return { moves, ply: moves.length, game: null };
}

async function openGame(id: number): Promise<Path> {
  const { game, moves } = await backend.masterGame(id);
  return { moves, ply: 0, game };
}

/** Continues a line with the most popular moves until it is worth practising. */
async function makeCourse(start: readonly string[], side: Side): Promise<Course> {
  const moves = [...start];
  let page = await backend.bookPage(moves);
  const name = page.opening?.name ?? "Your line";
  while (moves.length < COURSE_LENGTH && page.games >= COURSE_GAMES) {
    const [best] = page.replies;
    if (!best) break;
    moves.push(best.uci);
    page = await backend.bookPage(moves);
  }
  return { name, moves, side };
}

function Explorer({
  path,
  error,
  onPath,
  onOpen,
  onPractise,
}: {
  path: Path;
  error: string | null;
  onPath: (path: Path) => void;
  onOpen: (path: Promise<Path>) => void;
  onPractise: (moves: readonly string[], side: Side) => void;
}) {
  const { go } = useApp();
  const [search, setSearch] = useState("");
  const [flipped, setFlipped] = useState(false);
  const { moves: played, ply, game } = path;
  const moves = useMemo(() => replay({ start: START_FEN, moves: played }), [played]);
  const sans = useMemo(() => moves.map(({ san }) => san), [moves]);
  const here = useMemo(() => played.slice(0, ply), [played, ply]);
  const loadPage = useCallback(() => backend.bookPage(here), [here]);
  const { data: page, error: problem } = useLoad(loadPage);
  const fen = fenAt(START_FEN, moves, ply);
  const turn = sideToMove(fen);

  const last = moves[ply - 1];
  useEffect(() => {
    if (last) playMove(last.san);
  }, [last]);

  const look = useCallback(
    (next: number) => {
      onPath({ ...path, ply: Math.max(0, Math.min(played.length, next)) });
    },
    [path, played, onPath],
  );
  const follow = useCallback(
    (uci: string) => {
      if (played[ply] === uci) onPath({ ...path, ply: ply + 1 });
      else onPath({ moves: [...here, uci], ply: ply + 1, game: null });
    },
    [path, played, ply, here, onPath],
  );
  useKeys((key) => {
    if (key === "ArrowLeft") look(ply - 1);
    if (key === "ArrowRight") look(ply + 1);
    if (key === "ArrowUp") look(0);
    if (key === "ArrowDown") look(played.length);
  });

  const arrows = useMemo(
    () =>
      (page?.replies ?? [])
        .slice(0, 3)
        .map(({ uci }) => ({ uci, tone: "book" }) as const),
    [page],
  );

  return (
    <Table
      board={{
        fen,
        orientation: flipped ? "black" : "white",
        label: "Opening board",
        lastMove: played[ply - 1] ?? null,
        movable: ply < BOOK_PLIES ? turn : null,
        onMove: follow,
        arrows,
      }}
    >
      {game ? (
        <Sign
          tone="culture"
          title={`${lastName(game.white)} – ${lastName(game.black)} ${RESULTS[game.outcome]}`}
          text={`${game.event}, ${game.year}. ${page?.opening?.name ?? ""}`}
        >
          <button
            type="button"
            className="button"
            onClick={() => {
              onPath({ moves: here, ply, game: null });
            }}
          >
            Close the game
          </button>
        </Sign>
      ) : (
        <Sign
          tone="info"
          title={page?.opening?.name ?? "Openings"}
          text={
            page && page.games > 0
              ? `${page.opening ? `${page.opening.eco}. ` : ""}Played in ${page.games.toLocaleString("en")} tournament games.`
              : ply < BOOK_PLIES
                ? "No strong player went this way."
                : "The collection ends here, after 18 moves by each side."
          }
        >
          {ply > 0 && (
            <>
              <button
                type="button"
                className="button"
                data-kind="main"
                onClick={() => {
                  // An opening belongs to the side that made its last move.
                  onPractise(here, turn === "white" ? "black" : "white");
                }}
              >
                Practise
              </button>
              <button
                type="button"
                className="button"
                onClick={() => {
                  go({
                    name: "play",
                    from: {
                      line: { start: START_FEN, moves: here },
                      side: turn === "white" ? "black" : "white",
                    },
                  });
                }}
              >
                Play it
              </button>
            </>
          )}
        </Sign>
      )}
      {(error ?? problem) && <p role="alert">{error ?? problem}</p>}
      <input
        type="search"
        className="field"
        placeholder="Find an opening, such as Sicilian or B90"
        aria-label="Find an opening"
        value={search}
        onChange={(event) => {
          setSearch(event.target.value);
        }}
      />
      {search.trim() ? (
        <SearchResults
          text={search}
          onChoose={(id) => {
            setSearch("");
            onOpen(openOpening(id));
          }}
        />
      ) : (
        <>
          {page && <Replies page={page} turn={turn} onChoose={follow} />}
          <Scoresheet start={START_FEN} sans={sans} ply={ply} onSelect={look} />
          {!game && page && page.models.length > 0 && (
            <Models
              games={page.models}
              onChoose={(id) => {
                onOpen(openGame(id).then((next) => ({ ...next, ply })));
              }}
            />
          )}
        </>
      )}
      <div className="row">
        <button
          type="button"
          className="button"
          onClick={() => {
            setFlipped(!flipped);
          }}
        >
          Turn the board
        </button>
        <button
          type="button"
          className="button"
          disabled={played.length === 0}
          onClick={() => {
            onPath({ moves: [], ply: 0, game: null });
          }}
        >
          Back to the start
        </button>
      </div>
    </Table>
  );
}

/** Chess databases write `Carlsen, Magnus`. */
export function lastName(name: string): string {
  return name.split(",")[0] ?? name;
}

function SearchResults({
  text,
  onChoose,
}: {
  text: string;
  onChoose: (id: number) => void;
}) {
  const load = useCallback(() => backend.findOpenings(text), [text]);
  const { data: openings } = useLoad(load);
  if (openings?.length === 0) return <p className="soft">No opening has this name.</p>;
  return (
    <ul className="choices">
      {openings?.map(({ opening: { id, eco, name, games }, san }) => (
        <li key={id}>
          <button
            type="button"
            onClick={() => {
              onChoose(id);
            }}
          >
            <span className="soft">{eco}</span>
            <span>
              {name}
              <span className="opening-moves">{withNumbers(START_FEN, san)}</span>
            </span>
            <span className="soft number">{games.toLocaleString("en")}</span>
          </button>
        </li>
      ))}
    </ul>
  );
}

const total = ({ white, draws, black }: Reply) => white + draws + black;

function Replies({
  page,
  turn,
  onChoose,
}: {
  page: BookPage;
  turn: Side;
  onChoose: (uci: string) => void;
}) {
  if (page.replies.length === 0) return null;
  return (
    <section className="replies">
      <ResultLegend
        parts={[
          { name: "White wins", kind: "white" },
          { name: "Draw", kind: "draw" },
          { name: "Black wins", kind: "black" },
        ]}
      />
      <ul className="choices">
        {page.replies.slice(0, 6).map((reply) => {
          const { uci, san, white, draws, black } = reply;
          const points =
            ((turn === "white" ? white : black) + draws / 2) / total(reply);
          return (
            <li key={uci}>
              <button
                type="button"
                onClick={() => {
                  onChoose(uci);
                }}
              >
                <span className="notation">{san}</span>
                <ResultBar
                  parts={[
                    { name: "White wins", count: white, kind: "white" },
                    { name: "Draw", count: draws, kind: "draw" },
                    { name: "Black wins", count: black, kind: "black" },
                  ]}
                />
                <span className="number" title="Points for the side that moves">
                  {Math.round(points * 100)} %
                </span>
                <span className="soft number" title="Games">
                  {total(reply).toLocaleString("en")}
                </span>
              </button>
            </li>
          );
        })}
      </ul>
    </section>
  );
}

function Models({
  games,
  onChoose,
}: {
  games: readonly MasterGame[];
  onChoose: (id: number) => void;
}) {
  return (
    <section className="stack tight">
      <strong>Games to learn from</strong>
      <ul className="choices">
        {games.slice(0, 3).map(({ id, white, black, outcome, year }) => (
          <li key={id}>
            <button
              type="button"
              onClick={() => {
                onChoose(id);
              }}
            >
              <span>
                {lastName(white)} – {lastName(black)}
              </span>
              <span className="soft number">
                {RESULTS[outcome]}, {year}
              </span>
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}
