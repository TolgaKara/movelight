import { useCallback, useState } from "react";

import { useApp } from "../lib/app.ts";
import { backend } from "../lib/backend.ts";
import { useLoad } from "../lib/hooks.ts";
import { EVERYTHING, PATTERNS, THEME_GROUPS, themeText } from "../lib/themes.ts";
import type { Puzzle } from "../lib/types.ts";
import { PuzzleRun } from "../parts/puzzle-run.tsx";
import { Segments } from "../parts/segments.tsx";
import { Sign } from "../parts/sign.tsx";

type Difficulty = "easier" | "fitting" | "harder";

const OFFSETS: Record<Difficulty, number> = { easier: -250, fitting: 0, harder: 250 };

const GROUPS = [...THEME_GROUPS, { name: "Named checkmates", themes: PATTERNS }];

async function nextRepetition(): Promise<Puzzle | null> {
  const card = await backend.nextDue("puzzle");
  return card && backend.puzzle(card.subject);
}

export function Tactics({
  theme: first = EVERYTHING,
  repeat = false,
}: {
  theme?: string | undefined;
  repeat?: boolean | undefined;
}) {
  const { go } = useApp();
  const [theme, setTheme] = useState(first);
  const [difficulty, setDifficulty] = useState<Difficulty>("fitting");
  const { data: progress, reload } = useLoad(backend.progress);
  const { data: themes } = useLoad(backend.themes);
  const load = useCallback(
    () => (repeat ? nextRepetition() : backend.nextPuzzle(theme, OFFSETS[difficulty])),
    [repeat, theme, difficulty],
  );
  const option = (key: string) => {
    const count = themes?.find((one) => one.key === key)?.count;
    const text = count === undefined ? "" : ` (${count.toLocaleString("en")})`;
    return (
      <option key={key} value={key}>
        {themeText(key).name + text}
      </option>
    );
  };

  return (
    <PuzzleRun
      load={load}
      showMate={theme.startsWith("mate") || theme in PATTERNS}
      onAnswer={reload}
      empty={
        <Sign title="All repeated" text="No puzzle is waiting for another try today.">
          <button
            type="button"
            className="button"
            data-kind="main"
            onClick={() => {
              go({ name: "tactics" });
            }}
          >
            Solve new puzzles
          </button>
        </Sign>
      }
    >
      {repeat ? (
        <p className="soft">
          These puzzles went wrong before. They come back until you solve them.
        </p>
      ) : (
        <>
          <label className="stack tight">
            <strong>Theme</strong>
            <select
              className="field"
              value={theme}
              onChange={(event) => {
                setTheme(event.target.value);
              }}
            >
              {option(EVERYTHING)}
              {GROUPS.map((group) => (
                <optgroup key={group.name} label={group.name}>
                  {Object.keys(group.themes).map(option)}
                </optgroup>
              ))}
            </select>
          </label>
          <Segments
            label="Difficulty"
            value={difficulty}
            onChange={setDifficulty}
            options={[
              { value: "easier", label: "Easier" },
              { value: "fitting", label: "My level" },
              { value: "harder", label: "Harder" },
            ]}
          />
        </>
      )}
      {progress && (
        <dl className="facts">
          <div>
            <dt>Rating</dt>
            <dd>{progress.rating}</dd>
          </div>
          <div>
            <dt>Solved</dt>
            <dd>
              {progress.solved.toLocaleString("en")} of{" "}
              {progress.answered.toLocaleString("en")}
            </dd>
          </div>
          <div>
            <dt>Today</dt>
            <dd>{progress.answeredToday}</dd>
          </div>
        </dl>
      )}
    </PuzzleRun>
  );
}
