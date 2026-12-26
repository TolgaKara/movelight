import "./checkmates.css";

import { useCallback, useState } from "react";

import { kingOf, MiniBoard } from "../board/mini-board.tsx";
import { backend } from "../lib/backend.ts";
import { useLoad } from "../lib/hooks.ts";
import { type Pattern, PATTERNS } from "../lib/themes.ts";
import type { Ending } from "../lib/types.ts";
import { ENDINGS, EndingDrill } from "../parts/ending-drill.tsx";
import { moves } from "../parts/guide.tsx";
import { PuzzleRun } from "../parts/puzzle-run.tsx";

type Choice = { pattern: Pattern } | { ending: Ending } | null;

export function Checkmates() {
  const [choice, setChoice] = useState<Choice>(null);
  const leave = useCallback(() => {
    setChoice(null);
  }, []);
  if (choice && "pattern" in choice) {
    return <PatternRun pattern={choice.pattern} onLeave={leave} />;
  }
  if (choice) return <EndingDrill ending={choice.ending} onLeave={leave} />;
  return <Collection onChoose={setChoice} />;
}

function PatternRun({ pattern, onLeave }: { pattern: Pattern; onLeave: () => void }) {
  const load = useCallback(() => backend.nextPuzzle(pattern, 0), [pattern]);
  const { name, idea, example } = PATTERNS[pattern];
  return (
    <PuzzleRun load={load} showMate empty={null}>
      <div className="lesson">
        <MiniBoard
          fen={example}
          label={`Example of ${name}`}
          alarm={kingOf(example, "b")}
        />
        <div>
          <h2>{name}</h2>
          <p>{idea}</p>
        </div>
      </div>
      <div className="row">
        <button type="button" className="button" onClick={onLeave}>
          All checkmates
        </button>
      </div>
    </PuzzleRun>
  );
}

function Collection({ onChoose }: { onChoose: (choice: Choice) => void }) {
  const { data: themes, error } = useLoad(backend.themes);
  const { data: results } = useLoad(backend.themeResults);
  const { data: progress } = useLoad(backend.progress);
  return (
    <div className="page">
      <h1>Checkmates</h1>
      <section className="stack">
        <h2>Against the bare king</h2>
        <ul className="cards">
          {Object.entries(ENDINGS).map(([key, { name, example }]) => {
            const record = progress?.endings.find(({ ending }) => ending === key);
            return (
              <li key={key}>
                <button
                  type="button"
                  className="card"
                  onClick={() => {
                    onChoose({ ending: key as Ending });
                  }}
                >
                  <MiniBoard fen={example} label="" />
                  <strong>{name}</strong>
                  <span className="soft">
                    {record?.best ? `Best: ${moves(record.best)}` : "Not won yet"}
                  </span>
                </button>
              </li>
            );
          })}
        </ul>
      </section>
      <section className="stack">
        <h2>Patterns to know by heart</h2>
        {error && <p role="alert">{error}</p>}
        <ul className="cards">
          {Object.entries(PATTERNS).map(([key, { name, example }]) => {
            const count = themes?.find((theme) => theme.key === key)?.count;
            const result = results?.find((one) => one.theme === key);
            return (
              <li key={key}>
                <button
                  type="button"
                  className="card"
                  onClick={() => {
                    onChoose({ pattern: key as Pattern });
                  }}
                >
                  <MiniBoard fen={example} label="" alarm={kingOf(example, "b")} />
                  <strong>{name}</strong>
                  <span className="soft number">
                    {result
                      ? `${result.solved} of ${result.answered} solved`
                      : count && `${count.toLocaleString("en")} puzzles`}
                  </span>
                </button>
              </li>
            );
          })}
        </ul>
      </section>
    </div>
  );
}
