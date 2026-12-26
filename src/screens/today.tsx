import "./today.css";

import { useApp } from "../lib/app.ts";
import type { Place } from "../lib/app.ts";
import { backend } from "../lib/backend.ts";
import { useLoad } from "../lib/hooks.ts";
import { themeText } from "../lib/themes.ts";
import type { CardKind, Progress, ThemeResult } from "../lib/types.ts";
import { RatingChart } from "../parts/rating-chart.tsx";
import { Sign } from "../parts/sign.tsx";

/** New puzzles a day. Little and often works better than a lot at once. */
const DAILY_PUZZLES = 10;
/** With fewer answers, a weak theme may just be bad luck. */
const ENOUGH_ANSWERS = 5;

interface Destination {
  label: string;
  left: number;
  place: Place;
}

export function Today() {
  const { overview, go } = useApp();
  const { data: progress, error } = useLoad(backend.progress);
  const { data: results } = useLoad(backend.themeResults);
  if (error) return <p role="alert">{error}</p>;
  if (!progress) return null;
  const destinations = plan(progress).filter(({ left }) => left > 0);
  return (
    <div className="page today">
      <div className="stack">
        <h1>Today</h1>
        {overview.problem && (
          <Sign tone="stop" title="Training data is missing" text={overview.problem} />
        )}
        {destinations.length > 0 ? (
          <Route destinations={destinations} />
        ) : (
          <Sign
            emoji="✅"
            title="You have arrived"
            text="Everything for today is done. More is welcome, but not needed."
          >
            <button
              type="button"
              className="button"
              data-kind="main"
              onClick={() => {
                go({ name: "tactics" });
              }}
            >
              More tactics
            </button>
          </Sign>
        )}
        <Suggestions progress={progress} />
      </div>
      <div className="stack">
        <section className="panel">
          <div className="today-rating">
            <h2>Tactics rating</h2>
            <strong>{progress.rating}</strong>
          </div>
          <RatingChart history={progress.history} />
          <dl className="facts">
            <div>
              <dt>Days in a row</dt>
              <dd>{progress.streak}</dd>
            </div>
            <div>
              <dt>Puzzles solved</dt>
              <dd>
                {progress.answered === 0
                  ? "–"
                  : `${Math.round((progress.solved / progress.answered) * 100)} %`}
              </dd>
            </div>
            <div>
              <dt>Games reviewed</dt>
              <dd>
                {(progress.games - progress.gamesToReview).toLocaleString("en")} of{" "}
                {progress.games.toLocaleString("en")}
              </dd>
            </div>
          </dl>
        </section>
        <Weaknesses results={results ?? []} />
      </div>
    </div>
  );
}

function plan(progress: Progress): Destination[] {
  const due = (kind: CardKind) =>
    progress.due.find((entry) => entry.kind === kind)?.count ?? 0;
  return [
    {
      label: "Mistakes from your games",
      left: due("mistake"),
      place: { name: "games", mistakes: true },
    },
    {
      label: "Openings to repeat",
      left: due("opening"),
      place: { name: "openings", repeat: true },
    },
    {
      label: "Puzzles to repeat",
      left: due("puzzle"),
      place: { name: "tactics", repeat: true },
    },
    {
      label: "New tactics",
      left: Math.max(0, DAILY_PUZZLES - progress.answeredToday),
      place: { name: "tactics" },
    },
  ];
}

/** Like the signs that list the next towns and how far they are. */
function Route({ destinations }: { destinations: readonly Destination[] }) {
  const { go } = useApp();
  return (
    <section className="sign route" aria-label="Today's training">
      <ul>
        {destinations.map(({ label, left, place }) => (
          <li key={label}>
            <button
              type="button"
              onClick={() => {
                go(place);
              }}
            >
              <svg viewBox="0 0 24 24" aria-hidden>
                <path d="M2 12h14" />
                <path d="M12 4l9 8-9 8z" />
              </svg>
              <span>{label}</span>
              <span className="number">{left}</span>
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}

function Suggestions({ progress }: { progress: Progress }) {
  const { go } = useApp();
  const suggestions: { text: string; action: string; place: Place }[] = [];
  if (progress.games === 0) {
    suggestions.push({
      text: "Movelight finds the moments that cost you points and turns them into exercises.",
      action: "Import your games",
      place: { name: "games" },
    });
  } else if (progress.gamesToReview > 0) {
    suggestions.push({
      text: `${progress.gamesToReview} of your games have no review yet.`,
      action: "Review games",
      place: { name: "games" },
    });
  }
  if (progress.endings.every(({ won }) => won === 0)) {
    suggestions.push({
      text: "Can you win with king and rook against a king? Every winning endgame ends there.",
      action: "Practise checkmates",
      place: { name: "checkmates" },
    });
  }
  return (
    <ul className="suggestions">
      {suggestions.map(({ text, action, place }) => (
        <li key={action}>
          <p>{text}</p>
          <button
            type="button"
            className="button"
            onClick={() => {
              go(place);
            }}
          >
            {action}
          </button>
        </li>
      ))}
    </ul>
  );
}

function Weaknesses({ results }: { results: readonly ThemeResult[] }) {
  const { go } = useApp();
  const share = ({ solved, answered }: ThemeResult) => solved / answered;
  const weakest = results
    .filter((result) => result.answered >= ENOUGH_ANSWERS && share(result) < 0.7)
    .sort((a, b) => share(a) - share(b))
    .slice(0, 4);
  if (weakest.length === 0) return null;
  return (
    <section className="panel">
      <h2>Worth another look</h2>
      <ul className="choices">
        {weakest.map(({ theme, solved, answered }) => (
          <li key={theme}>
            <button
              type="button"
              onClick={() => {
                go({ name: "tactics", theme });
              }}
            >
              <span>{themeText(theme).name}</span>
              <span className="soft number">
                {solved} of {answered} solved
              </span>
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}
