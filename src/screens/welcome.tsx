import "./welcome.css";

import { type SubmitEvent, useState } from "react";

import { useApp } from "../lib/app.ts";
import { Sign } from "../parts/sign.tsx";

const LOWEST = 400;
const HIGHEST = 3000;

const STARTS = [
  { rating: 600, name: "I have just learned the rules" },
  { rating: 1000, name: "I play now and then" },
  { rating: 1400, name: "I play regularly" },
  { rating: 1800, name: "I play in a club" },
  { rating: 2200, name: "I win tournaments" },
];

/** A fitting opponent for the first game. */
function levelFor(rating: number): number {
  const limits = [700, 1000, 1300, 1450, 1600, 1800, 2000, 2200, 2450, 2700, 2900];
  const index = limits.findIndex((limit) => rating < limit);
  return index === -1 ? limits.length + 1 : index + 1;
}

export function Welcome() {
  const { update } = useApp();
  const [text, setText] = useState("");
  const rating = Number(text);
  const valid = Number.isInteger(rating) && rating >= LOWEST && rating <= HIGHEST;

  function begin(startRating: number) {
    update({ startRating, level: levelFor(startRating) });
  }

  function submit(event: SubmitEvent) {
    event.preventDefault();
    if (valid) begin(rating);
  }

  return (
    <main className="alone">
      <div className="welcome">
        <Sign
          title="Where do you start?"
          text="Movelight picks puzzles and opponents that fit you. It adapts as you improve."
        />
        <ul className="choices">
          {STARTS.map((start) => (
            <li key={start.rating}>
              <button
                type="button"
                onClick={() => {
                  begin(start.rating);
                }}
              >
                <span>{start.name}</span>
                <span className="soft number">about {start.rating}</span>
              </button>
            </li>
          ))}
        </ul>
        <form className="row" onSubmit={submit}>
          <label htmlFor="rating">Or enter your online rating:</label>
          <input
            id="rating"
            className="field"
            inputMode="numeric"
            placeholder="1250"
            value={text}
            onChange={(event) => {
              setText(event.target.value);
            }}
          />
          <button type="submit" className="button" data-kind="main" disabled={!valid}>
            Start
          </button>
        </form>
        {text.length >= 3 && !valid && (
          <p role="alert">
            The rating has to be between {LOWEST} and {HIGHEST}.
          </p>
        )}
      </div>
    </main>
  );
}
