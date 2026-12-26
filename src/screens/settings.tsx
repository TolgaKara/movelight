import { useApp } from "../lib/app.ts";
import { backend } from "../lib/backend.ts";
import { useStore } from "../lib/store.ts";
import { Segments } from "../parts/segments.tsx";
import { Toggle } from "../parts/toggle.tsx";
import { botState } from "./bot-state.ts";

const SOURCES = [
  {
    what: "Stockfish 19",
    from: "the Stockfish developers, GPL 3.0",
    url: "https://github.com/official-stockfish/Stockfish",
  },
  {
    what: "Puzzles and opening names",
    from: "Lichess, public domain",
    url: "https://database.lichess.org/",
  },
  {
    what: "Tournament games",
    from: "Lichess, from its broadcasts, CC BY-SA 4.0",
    url: "https://database.lichess.org/#broadcasts",
  },
  {
    what: "Chessnut pieces",
    from: "Alexis Luengas, Apache 2.0",
    url: "https://github.com/LexLuengas/chessnut-pieces",
  },
  {
    what: "Overpass typeface",
    from: "the Overpass project authors, OFL 1.1",
    url: "https://github.com/RedHatOfficial/Overpass",
  },
];

export function SettingsScreen() {
  const { overview, settings, update, go } = useApp();
  const { data } = overview;
  const bot = useStore(botState).name;
  return (
    <div className="page settings">
      <h1>Settings</h1>
      <section className="stack">
        <Segments
          label="Appearance"
          value={settings.appearance}
          options={[
            { value: "system", label: "Like the system" },
            { value: "light", label: "Day" },
            { value: "dark", label: "Night" },
          ]}
          onChange={(appearance) => {
            update({ appearance });
          }}
        />
        <Segments
          label="Arrows for good moves"
          value={String(settings.choices)}
          options={[
            { value: "1", label: "Best move" },
            { value: "2", label: "Best two" },
            { value: "3", label: "Best three" },
          ]}
          onChange={(choices) => {
            update({ choices: Number(choices) });
          }}
        />
        <Toggle
          label="Sounds"
          checked={settings.sound}
          onChange={(sound) => {
            update({ sound });
          }}
        />
      </section>
      <section className="stack">
        <h2>Lichess bot</h2>
        <p>
          Stockfish can play on Lichess on its own. Lichess allows that only for
          accounts with the title BOT.
        </p>
        <div className="row">
          <button
            type="button"
            className="button"
            onClick={() => {
              go({ name: "bot" });
            }}
          >
            {bot === null ? "Set up a bot" : `Go to ${bot}`}
          </button>
        </div>
      </section>
      <section className="stack">
        <h2>What is inside</h2>
        {data && (
          <dl className="facts">
            <div>
              <dt>Puzzles</dt>
              <dd>{data.puzzles.toLocaleString("en")}</dd>
            </div>
            <div>
              <dt>Tournament games</dt>
              <dd>{data.games.toLocaleString("en")}</dd>
            </div>
            <div>
              <dt>Openings</dt>
              <dd>{data.openings.toLocaleString("en")}</dd>
            </div>
          </dl>
        )}
        <ul className="stack tight">
          {SOURCES.map(({ what, from, url }) => (
            <li key={what} className="row">
              <span>
                <strong>{what}</strong> <span className="soft">by {from}</span>
              </span>
              <button
                type="button"
                className="link"
                onClick={() => void backend.openUrl(url)}
              >
                Source
              </button>
            </li>
          ))}
        </ul>
        <p className="soft">
          Movelight {overview.version}. Your progress stays on this computer. The
          application goes online only when you import games or connect a bot.
        </p>
      </section>
      <section className="stack">
        <h2>Keyboard</h2>
        <dl className="keys">
          {[
            ["← →", "Step through the moves"],
            ["↑ ↓", "First and last position"],
            ["H", "Show the way, or give a hint"],
            ["N", "Next mistake in a review"],
            ["Enter", "Next exercise"],
          ].map(([key, what]) => (
            <div key={key}>
              <dt>{key}</dt>
              <dd>{what}</dd>
            </div>
          ))}
        </dl>
      </section>
    </div>
  );
}
