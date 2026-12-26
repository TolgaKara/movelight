import "./bot.css";

import { type SubmitEvent, useEffect, useMemo, useState } from "react";

import { useApp } from "../lib/app.ts";
import { backend } from "../lib/backend.ts";
import { fenAt, replay, sideToMove } from "../lib/chess.ts";
import { useLoad } from "../lib/hooks.ts";
import { chancesFor, mateFor } from "../lib/score.ts";
import { useStore } from "../lib/store.ts";
import type { BotGame, BotRules, Level } from "../lib/types.ts";
import { moves as countMoves } from "../parts/guide.tsx";
import { Scoresheet } from "../parts/scoresheet.tsx";
import { type Distance, Sign } from "../parts/sign.tsx";
import { Table } from "../parts/table.tsx";
import { Toggle } from "../parts/toggle.tsx";
import {
  botState,
  challenge,
  loadStatus,
  resultOf,
  signIn,
  signOut,
  start,
  stop,
} from "./bot-state.ts";

/** Weaker levels cannot plan their time. */
const FIRST_LEVEL_WITH_CLOCK = 4;
const FULL_STRENGTH = 12;
const CLOCKS = [
  { minutes: 3, increment: 2 },
  { minutes: 5, increment: 3 },
  { minutes: 10, increment: 5 },
  { minutes: 15, increment: 10 },
];

export function BotScreen() {
  const bot = useStore(botState);
  useEffect(() => {
    void loadStatus();
  }, []);
  if (!bot.known) return null;
  if (bot.name === null) return <Connection error={bot.error} />;
  if (bot.game && (bot.playing || bot.game.ended === null)) {
    return <LiveGame game={bot.game} />;
  }
  return <Lobby name={bot.name} />;
}

function Connection({ error }: { error: string | null }) {
  const [token, setToken] = useState("");
  const [busy, setBusy] = useState(false);

  async function connect(event: SubmitEvent) {
    event.preventDefault();
    setBusy(true);
    await signIn(token);
    setBusy(false);
  }

  return (
    <div className="page bot-setup">
      <h1>Let Stockfish play on Lichess</h1>
      <p>
        Lichess welcomes engines, as long as everybody can see that they are engines.
        That is why a bot needs an account of its own, marked with the title BOT.
        Movelight refuses every other account, including your own one.
      </p>
      <ol className="steps">
        <li>
          <div>
            <strong>Create a second Lichess account.</strong> Do not play a single game
            with it, because only an unused account can become a bot.
          </div>
          <Link url="https://lichess.org/signup">Open the registration</Link>
        </li>
        <li>
          <div>
            <strong>Create an access token</strong> while you are signed in with the new
            account. The permission for the bot API is already selected.
          </div>
          <Link url="https://lichess.org/account/oauth/token/create?scopes[]=bot:play&description=Movelight">
            Create a token
          </Link>
        </li>
        <li>
          <div>
            <strong>Turn the account into a bot.</strong> This is final, so Movelight
            leaves it to you. Put your token into this command and run it in a terminal:
            <code>
              curl -d &quot;&quot; https://lichess.org/api/bot/account/upgrade -H
              &quot;Authorization: Bearer YOUR_TOKEN&quot;
            </code>
          </div>
        </li>
        <li>
          <form className="row" onSubmit={(event) => void connect(event)}>
            <input
              type="password"
              className="field"
              aria-label="Access token"
              placeholder="Paste the token here"
              autoComplete="off"
              value={token}
              onChange={(event) => {
                setToken(event.target.value);
              }}
            />
            <button
              type="submit"
              className="button"
              data-kind="main"
              disabled={busy || !token.trim()}
            >
              Connect the bot
            </button>
          </form>
        </li>
      </ol>
      {error && <p role="alert">{error}</p>}
      <p className="soft">
        The token stays in the password store of your computer and is sent only to
        Lichess.
      </p>
    </div>
  );
}

function Link({ url, children }: { url: string; children: string }) {
  return (
    <button type="button" className="button" onClick={() => void backend.openUrl(url)}>
      {children}
    </button>
  );
}

function Lobby({ name }: { name: string }) {
  const { overview } = useApp();
  const { playing, error } = useStore(botState);
  const [rules, setRules] = useState<BotRules>({
    level: FULL_STRENGTH,
    rated: false,
    people: false,
  });
  return (
    <div className="page bot-lobby">
      <div className="stack">
        <Sign
          title={name}
          text={
            playing
              ? "Online and waiting for challenges."
              : "Ready. The bot plays one game at a time."
          }
        >
          {playing ? (
            <button
              type="button"
              className="button"
              data-kind="main"
              onClick={() => void stop()}
            >
              Stop the bot
            </button>
          ) : (
            <button
              type="button"
              className="button"
              data-kind="main"
              onClick={() => void start(rules)}
            >
              Start the bot
            </button>
          )}
        </Sign>
        {error && <p role="alert">{error}</p>}
        <section className="panel">
          <h2>Rules</h2>
          <label className="stack tight">
            <strong>Strength</strong>
            <select
              className="field"
              value={rules.level}
              disabled={playing}
              onChange={(event) => {
                setRules({ ...rules, level: Number(event.target.value) });
              }}
            >
              {overview.levels
                .filter(({ id }) => id >= FIRST_LEVEL_WITH_CLOCK)
                .map((level: Level) => (
                  <option key={level.id} value={level.id}>
                    {level.name}
                    {level.elo === null ? "" : ` (${level.elo})`}
                  </option>
                ))}
            </select>
          </label>
          <Toggle
            label="Rated games"
            note="Without this, the bot plays casual games only."
            checked={rules.rated}
            disabled={playing}
            onChange={(rated) => {
              setRules({ ...rules, rated });
            }}
          />
          <Toggle
            label="Challenges from people"
            note="They see the BOT title before they challenge."
            checked={rules.people}
            disabled={playing}
            onChange={(people) => {
              setRules({ ...rules, people });
            }}
          />
        </section>
        <div className="row">
          <button
            type="button"
            className="button"
            data-kind="quiet"
            onClick={() => void signOut()}
          >
            Forget this account
          </button>
        </div>
      </div>
      <div className="stack">
        {playing && <Opponents rated={rules.rated} />}
        <Log />
      </div>
    </div>
  );
}

function Opponents({ rated }: { rated: boolean }) {
  const { data: bots, error } = useLoad(backend.botOpponents);
  const [clock, setClock] = useState(1);
  const { minutes, increment } = CLOCKS[clock] ?? { minutes: 5, increment: 3 };
  return (
    <section className="panel">
      <div className="row spread">
        <h2>Challenge another bot</h2>
        <select
          className="field"
          aria-label="Time"
          value={clock}
          onChange={(event) => {
            setClock(Number(event.target.value));
          }}
        >
          {CLOCKS.map((option, index) => (
            <option key={index} value={index}>
              {option.minutes} min + {option.increment} s
            </option>
          ))}
        </select>
      </div>
      {error && <p role="alert">{error}</p>}
      <ul className="choices bot-opponents">
        {bots?.map((bot) => (
          <li key={bot.name}>
            <button
              type="button"
              onClick={() => void challenge(bot.name, minutes, increment, rated)}
            >
              <span>{bot.name}</span>
              <span className="soft number">
                {(minutes < 10 ? bot.blitz : bot.rapid) ?? "–"}
              </span>
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}

function Log() {
  const { log } = useStore(botState);
  if (log.length === 0) return null;
  return (
    <section className="panel">
      <h2>What happened</h2>
      <ol className="bot-log" role="log">
        {log.map(({ id, text }) => (
          <li key={id}>{text}</li>
        ))}
      </ol>
    </section>
  );
}

function LiveGame({ game }: { game: BotGame }) {
  const { playing, stopping } = useStore(botState);
  const { side, startFen, opponent, opponentRating, opponentIsBot, score, ended } =
    game;
  const moves = useMemo(
    () => replay({ start: startFen, moves: game.moves }),
    [startFen, game.moves],
  );
  const sans = useMemo(() => moves.map(({ san }) => san), [moves]);
  const fen = fenAt(startFen, moves, moves.length);
  const thinking = ended === null && sideToMove(fen) === side;
  const mate = score && mateFor(score, side);
  const clocks: Distance[] = [
    { label: "Your bot", value: formatClock(own(game)) },
    { label: opponent, value: formatClock(theirs(game)) },
  ];
  if (score) {
    clocks.push(
      mate
        ? { label: "Checkmate", value: countMoves(mate) }
        : { label: "Chances", value: `${Math.round(chancesFor(score, side))} %` },
    );
  }
  return (
    <Table
      score={score}
      board={{
        fen,
        orientation: side,
        label: `Your bot plays ${side} against ${opponent}`,
        lastMove: game.moves.at(-1) ?? null,
      }}
    >
      <Sign
        tone={ended === null ? "guide" : "info"}
        title={
          ended === null ? (thinking ? "Your bot thinks" : "Waiting") : "Game over"
        }
        text={
          ended === null
            ? `Against ${opponent}${opponentIsBot ? " (bot)" : ""}, ${opponentRating ?? "unrated"}`
            : resultOf(game)
        }
        distances={clocks}
      />
      <Scoresheet
        start={startFen}
        sans={sans}
        ply={sans.length}
        onSelect={() => {
          // The board always shows the current position.
        }}
      />
      <Log />
      <div className="row">
        {stopping ? (
          <p>The bot stops after this game.</p>
        ) : (
          playing && (
            <button type="button" className="button" onClick={() => void stop()}>
              Stop after this game
            </button>
          )
        )}
        <button
          type="button"
          className="button"
          data-kind="quiet"
          onClick={() => void backend.openUrl(game.url)}
        >
          Watch on Lichess
        </button>
      </div>
    </Table>
  );
}

const own = (game: BotGame) =>
  game.side === "white" ? game.whiteMillis : game.blackMillis;
const theirs = (game: BotGame) =>
  game.side === "white" ? game.blackMillis : game.whiteMillis;

function formatClock(millis: number): string {
  const seconds = Math.floor(millis / 1000);
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
}
