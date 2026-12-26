import { describe, expect, it } from "vitest";

import type { BotEvent, BotGame } from "../lib/types.ts";
import { type BotState, botState, follow, resultOf } from "./bot-state.ts";

const start: BotState = {
  ...botState.get(),
  known: true,
  name: "my-bot",
  playing: true,
};

const game: BotGame = {
  id: "abc",
  url: "https://lichess.org/abc",
  side: "white",
  opponent: "rival",
  opponentRating: 2000,
  opponentIsBot: true,
  startFen: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
  moves: [],
  whiteMillis: 60_000,
  blackMillis: 60_000,
  score: null,
  ended: null,
  winner: null,
};

const texts = (state: BotState) => state.log.map(({ text }) => text);

describe("follow", () => {
  it("writes down the start and the end of a game, but not every move", () => {
    const events: BotEvent[] = [
      { type: "game", ...game },
      { type: "game", ...game, moves: ["e2e4"] },
      { type: "game", ...game, ended: "mate", winner: "white" },
    ];
    const end = events.reduce(follow, start);
    expect(texts(end)).toEqual(["Won against rival.", "Started a game against rival."]);
    expect(end.game?.ended).toBe("mate");
  });

  it("gives every note a number of its own and forgets the oldest ones", () => {
    let state = start;
    for (let count = 0; count < 50; count += 1) {
      state = follow(state, { type: "declined", by: `bot ${count}` });
    }
    expect(state.log).toHaveLength(30);
    expect(state.log[0]?.text).toBe("bot 49 did not want to play.");
    expect(new Set(state.log.map(({ id }) => id)).size).toBe(30);
  });

  it("knows that the bot has stopped, and why", () => {
    const state = follow(
      { ...start, stopping: true },
      { type: "stopped", message: "Lichess refused the token." },
    );
    expect(state).toMatchObject({
      playing: false,
      stopping: false,
      error: "Lichess refused the token.",
    });
  });
});

describe("resultOf", () => {
  it.each([
    [{ ended: "mate", winner: "white" }, "Won against rival."],
    [{ ended: "outoftime", winner: "black" }, "Lost against rival."],
    [{ ended: "stalemate", winner: null }, "Draw against rival."],
    [{ ended: "aborted", winner: null }, "The game against rival was cancelled."],
  ] as const)("%o", (end, text) => {
    expect(resultOf({ ...game, ...end })).toBe(text);
  });
});
