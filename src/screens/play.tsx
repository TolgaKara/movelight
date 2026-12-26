import "./play.css";

import { useCallback, useEffect, useMemo, useState } from "react";

import { useApp } from "../lib/app.ts";
import { backend } from "../lib/backend.ts";
import {
  type Ending,
  endingOf,
  fenAt,
  type Line,
  type Move,
  NEW_LINE,
  other,
  replay,
} from "../lib/chess.ts";
import { useCoach, useKeys, useLoad } from "../lib/hooks.ts";
import { playMove as playMoveSound } from "../lib/sound.ts";
import { useStore } from "../lib/store.ts";
import type { Guidance, Side, Verdict } from "../lib/types.ts";
import { isPoor, VERDICTS } from "../lib/verdicts.ts";
import { GuideSign, moves as countMoves, useGuidance } from "../parts/guide.tsx";
import { Scoresheet } from "../parts/scoresheet.tsx";
import { Segments } from "../parts/segments.tsx";
import { Sign } from "../parts/sign.tsx";
import { Table } from "../parts/table.tsx";
import {
  answer,
  currentGame,
  type Game,
  isPlayersTurn,
  playMove,
  resign,
  startGame,
  takeBack,
  turnOf,
} from "./play-game.ts";

const GUIDANCE: { value: Guidance; label: string }[] = [
  { value: "always", label: "Always" },
  { value: "onRequest", label: "On request" },
  { value: "never", label: "Never" },
];

export function Play({ from }: { from?: { line: Line; side: Side } }) {
  const game = useStore(currentGame);
  const [preparing, setPreparing] = useState(from !== undefined || game === null);
  if (preparing || !game) {
    return (
      <Preparation
        line={from?.line ?? NEW_LINE}
        side={from?.side ?? null}
        onStart={() => {
          setPreparing(false);
        }}
        onCancel={
          game
            ? () => {
                setPreparing(false);
              }
            : undefined
        }
      />
    );
  }
  return (
    <Running
      game={game}
      onNewGame={() => {
        setPreparing(true);
      }}
    />
  );
}

type Seat = Side | "random";

function Preparation({
  line,
  side,
  onStart,
  onCancel,
}: {
  line: Line;
  side: Side | null;
  onStart: () => void;
  onCancel: (() => void) | undefined;
}) {
  const { overview, settings, update } = useApp();
  const [seat, setSeat] = useState<Seat>(side ?? "white");
  const [friend, setFriend] = useState(false);
  const moves = useMemo(() => replay(line), [line]);
  const fen = fenAt(line.start, moves, moves.length);

  function start() {
    const random = Math.random() < 0.5 ? "white" : "black";
    const chosen = seat === "random" ? random : seat;
    startGame(line, chosen, friend ? null : settings.level);
    onStart();
  }

  return (
    <Table
      board={{
        fen,
        orientation: seat === "black" ? "black" : "white",
        label: "The position the game starts from",
        lastMove: line.moves.at(-1) ?? null,
      }}
    >
      <h1>New game</h1>
      <Segments
        label="Your colour"
        value={seat}
        onChange={setSeat}
        options={[
          { value: "white", label: "White" },
          { value: "black", label: "Black" },
          { value: "random", label: "Random" },
        ]}
      />
      <Segments
        label={friend ? "Show both of you the way" : "Show me the way"}
        value={settings.guidance}
        options={GUIDANCE}
        onChange={(guidance) => {
          update({ guidance });
        }}
      />
      <fieldset className="levels">
        <legend>Opponent</legend>
        <div>
          <label>
            <input
              type="radio"
              name="level"
              checked={friend}
              onChange={() => {
                setFriend(true);
              }}
            />
            <span>A friend</span>
            <span className="soft">at this screen</span>
          </label>
          {overview.levels.map((level) => (
            <label key={level.id}>
              <input
                type="radio"
                name="level"
                checked={!friend && level.id === settings.level}
                onChange={() => {
                  setFriend(false);
                  update({ level: level.id });
                }}
              />
              <span>{level.name}</span>
              <span className="number soft">{level.elo ?? ""}</span>
            </label>
          ))}
        </div>
      </fieldset>
      <div className="row">
        <button type="button" className="button" data-kind="main" onClick={start}>
          Start game
        </button>
        {onCancel && (
          <button type="button" className="button" data-kind="quiet" onClick={onCancel}>
            Back to the running game
          </button>
        )}
      </div>
    </Table>
  );
}

function Running({ game, onNewGame }: { game: Game; onNewGame: () => void }) {
  const { overview, settings, update } = useApp();
  const { line, judgements } = game;
  const moves = useMemo(() => replay(line), [line]);
  const ending = useMemo(() => endingOf(line), [line]);
  const over = game.resigned !== null || ending !== null;
  const count = moves.length;
  const friend = game.level === null;
  // The signs speak to whoever is to move at this screen.
  const side = friend ? turnOf(game) : game.side;
  const [turned, setTurned] = useState(false);
  const orientation = turned ? other(game.side) : game.side;

  // Looking at an earlier position ends with the next move.
  const [view, setView] = useState({ of: line, ply: count });
  const [asked, setAsked] = useState<Line | null>(null);
  const ply = view.of === line ? view.ply : count;
  const live = ply === count;
  const look = useCallback(
    (next: number) => {
      setView({ of: line, ply: Math.max(0, Math.min(count, next)) });
    },
    [line, count],
  );

  const yourTurn = isPlayersTurn(game) && !over;
  const mayHelp = settings.guidance !== "never";
  const { advice, score, error } = useCoach(
    yourTurn && mayHelp ? line : null,
    settings.choices,
  );
  const helping = settings.guidance === "always" || asked === line;
  const visible = live && yourTurn && helping ? advice : null;
  const now = fenAt(line.start, moves, count);
  const guidance = useGuidance(now, side, visible);

  const last = moves.at(-1);
  useEffect(() => {
    if (last) playMoveSound(last.san);
  }, [last]);

  useKeys((key) => {
    if (key === "ArrowLeft") look(ply - 1);
    if (key === "ArrowRight") look(ply + 1);
    if (key === "ArrowUp") look(0);
    if (key === "ArrowDown") look(count);
    if (key === "h" && yourTurn && mayHelp) setAsked(line);
  });

  const sans = useMemo(() => moves.map((move) => move.san), [moves]);
  const verdicts = useMemo(
    () => new Map([...judgements].map(([at, { verdict }]) => [at, verdict])),
    [judgements],
  );
  const lastOwn = !friend && isPlayersTurn(game) ? count - 1 : count;
  const viewed = live ? lastOwn : ply;
  const judgement = judgements.get(viewed);
  const level = overview.levels.find(({ id }) => id === game.level);

  return (
    <Table
      score={
        mayHelp
          ? ending?.kind === "checkmate"
            ? mateIn(ending.winner)
            : score
          : undefined
      }
      board={{
        fen: fenAt(line.start, moves, ply),
        orientation,
        label: friend ? "A game between friends" : `You play ${side}`,
        lastMove: line.moves[ply - 1] ?? null,
        movable: live && yourTurn ? side : null,
        onMove: playMove,
        arrows: guidance.arrows,
        badge: guidance.badge,
      }}
    >
      {over ? (
        <Result game={game} ending={ending} onNewGame={onNewGame} />
      ) : game.error ? (
        <Sign tone="stop" title="The opponent does not answer" text={game.error}>
          <button type="button" className="button" onClick={() => void answer()}>
            Try again
          </button>
        </Sign>
      ) : visible ? (
        <GuideSign
          fen={now}
          side={side}
          orientation={orientation}
          advice={visible}
          shared={friend}
        />
      ) : yourTurn ? (
        <Sign
          title={friend ? `${COLOURS[side]} to move` : "Your move"}
          text={
            error ?? (helping && mayHelp ? "Looking ahead…" : "What would you play?")
          }
        >
          {mayHelp && !helping && (
            <button
              type="button"
              className="button"
              data-kind="main"
              onClick={() => {
                look(count);
                setAsked(line);
              }}
            >
              {friend ? "Show us the way" : "Show me the way"}
            </button>
          )}
        </Sign>
      ) : (
        <Sign
          title={`${level?.name ?? "The opponent"} is thinking`}
          text="Wait for the answer."
        />
      )}

      {mayHelp && judgement && (
        <Comment move={moves[viewed - 1]} judgement={judgement} />
      )}
      <BookNote moves={line} ply={ply} />

      <Scoresheet
        start={line.start}
        sans={sans}
        ply={ply}
        onSelect={look}
        {...(mayHelp && { verdicts })}
      />

      {!over && (
        <Segments
          label={friend ? "Show both of you the way" : "Show me the way"}
          value={settings.guidance}
          options={GUIDANCE}
          onChange={(value) => {
            update({ guidance: value });
          }}
        />
      )}
      <div className="row">
        <button
          type="button"
          className="button"
          disabled={lastOwn < 1}
          onClick={() => {
            takeBack();
          }}
        >
          Take back
        </button>
        {!over && (
          <button type="button" className="button" onClick={resign}>
            Resign
          </button>
        )}
        {friend && (
          <button
            type="button"
            className="button"
            onClick={() => {
              setTurned(!turned);
            }}
          >
            Turn the board
          </button>
        )}
        {!live && (
          <button
            type="button"
            className="button"
            data-kind="quiet"
            onClick={() => {
              look(count);
            }}
          >
            Back to the game
          </button>
        )}
      </div>
    </Table>
  );
}

const COLOURS: Record<Side, string> = { white: "White", black: "Black" };

function mateIn(winner: Side) {
  return { kind: "mate", value: winner === "white" ? 1 : -1 } as const;
}

const DRAWS: Record<Exclude<Ending["kind"], "checkmate">, string> = {
  stalemate: "Stalemate: there is no legal move left, but no check either.",
  material: "Neither side has enough pieces left for checkmate.",
  repetition: "The same position came up for the third time.",
  fiftyMoves: "Fifty moves went by without a capture or a pawn move.",
};

function Result({
  game,
  ending,
  onNewGame,
}: {
  game: Game;
  ending: Ending | null;
  onNewGame: () => void;
}) {
  const number = countMoves(Math.ceil(game.line.moves.length / 2));
  const again = (
    <button type="button" className="button" data-kind="main" onClick={onNewGame}>
      New game
    </button>
  );
  if (ending?.kind === "checkmate") {
    if (game.level === null) {
      return (
        <Sign
          emoji="🏁"
          title={`Checkmate, ${COLOURS[ending.winner]} won`}
          text={`After ${number}.`}
        >
          {again}
        </Sign>
      );
    }
    const won = ending.winner === game.side;
    return (
      <Sign
        tone={won ? "guide" : "stop"}
        emoji="🏁"
        title={won ? "Checkmate, you won" : "Checkmate, you lost"}
        text={`After ${number}.`}
      >
        {again}
      </Sign>
    );
  }
  if (ending) {
    return (
      <Sign tone="warning" title="Draw" text={DRAWS[ending.kind]}>
        {again}
      </Sign>
    );
  }
  const quitter = game.level === null && game.resigned;
  return (
    <Sign
      tone="stop"
      title={`${quitter ? COLOURS[quitter] : "You"} resigned`}
      text={`After ${number}.`}
    >
      {again}
    </Sign>
  );
}

export function Comment({
  move,
  judgement,
}: {
  move: Move | undefined;
  judgement: { verdict: Verdict; bestSan: string; bestLine: readonly string[] };
}) {
  if (!move) return null;
  const { emoji, name } = VERDICTS[judgement.verdict];
  return (
    <p className="comment">
      <span aria-hidden>{emoji}</span> <span className="notation">{move.san}</span>{" "}
      {name.toLowerCase()}.
      {isPoor(judgement.verdict) && (
        <>
          {" "}
          Better was <span className="notation">{judgement.bestSan}</span>
          {judgement.bestLine.length > 1 && (
            <>
              , then{" "}
              <span className="notation">
                {judgement.bestLine.slice(1, 4).join(" ")}
              </span>
            </>
          )}
          .
        </>
      )}
    </p>
  );
}

/** The name of the opening and what strong players do here. */
function BookNote({ moves, ply }: { moves: Line; ply: number }) {
  const load = useCallback(
    () =>
      moves.start === NEW_LINE.start
        ? backend.bookPage(moves.moves.slice(0, ply))
        : Promise.resolve(null),
    [moves, ply],
  );
  const { data: page } = useLoad(load);
  if (!page || (!page.opening && page.replies.length === 0)) return null;
  const share = (count: number) => `${Math.round((count / page.games) * 100)} %`;
  return (
    <p className="book-note">
      {page.opening && <strong>{page.opening.name}</strong>}
      {page.replies.length > 0 && (
        <span>
          Masters play{" "}
          {page.replies.slice(0, 3).map(({ uci, san, white, draws, black }, index) => (
            <span key={uci}>
              {index > 0 && ", "}
              <span className="notation">{san}</span> {share(white + draws + black)}
            </span>
          ))}
        </span>
      )}
    </p>
  );
}
