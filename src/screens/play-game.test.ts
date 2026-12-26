import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { backend } from "../lib/backend.ts";
import { NEW_LINE } from "../lib/chess.ts";
import type { Judgement } from "../lib/types.ts";
import {
  currentGame,
  isPlayersTurn,
  playMove,
  resign,
  startGame,
  takeBack,
  turnOf,
} from "./play-game.ts";

const LEVEL = 3;

const judgement: Judgement = {
  verdict: "good",
  best: "d2d4",
  bestSan: "d4",
  bestLine: ["d4"],
  chancesBefore: 52,
  chancesAfter: 51,
};

const moves = () => currentGame.get()?.line.moves;

beforeEach(() => {
  vi.useFakeTimers();
  vi.spyOn(backend, "newGame").mockResolvedValue(null);
  vi.spyOn(backend, "judgeMove").mockResolvedValue(judgement);
});

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

describe("a game against Stockfish", () => {
  it("goes back and forth", async () => {
    const answer = vi.spyOn(backend, "opponentMove").mockResolvedValue("e7e5");
    startGame(NEW_LINE, "white", LEVEL);
    playMove("e2e4");
    expect(moves()).toEqual(["e2e4"]);
    await vi.runAllTimersAsync();
    expect(moves()).toEqual(["e2e4", "e7e5"]);
    expect(answer).toHaveBeenCalledExactlyOnceWith(
      { ...NEW_LINE, moves: ["e2e4"] },
      LEVEL,
    );
    expect(currentGame.get()?.judgements.get(1)).toEqual(judgement);
  });

  it("lets Stockfish begin when the player has Black", async () => {
    vi.spyOn(backend, "opponentMove").mockResolvedValue("d2d4");
    startGame(NEW_LINE, "black", LEVEL);
    playMove("e7e5");
    expect(moves()).toEqual([]);
    await vi.runAllTimersAsync();
    expect(moves()).toEqual(["d2d4"]);
  });

  it("takes back the player's move together with the answer and the verdict", async () => {
    vi.spyOn(backend, "opponentMove").mockResolvedValue("e7e5");
    startGame(NEW_LINE, "white", LEVEL);
    playMove("e2e4");
    await vi.runAllTimersAsync();
    takeBack();
    const game = currentGame.get();
    expect(game?.line.moves).toEqual([]);
    expect(game?.judgements.size).toBe(0);
    expect(game && isPlayersTurn(game)).toBe(true);
  });

  it("ignores an answer to a move that was taken back", async () => {
    vi.spyOn(backend, "opponentMove").mockResolvedValue("e7e5");
    startGame(NEW_LINE, "white", LEVEL);
    playMove("e2e4");
    takeBack();
    playMove("d2d4");
    await vi.runAllTimersAsync();
    // Only one of the two answers arrives on the board.
    expect(moves()).toEqual(["d2d4", "e7e5"]);
    expect([...(currentGame.get()?.judgements.keys() ?? [])]).toEqual([1]);
  });

  it("is over after giving up", async () => {
    vi.spyOn(backend, "opponentMove").mockResolvedValue("e7e5");
    startGame(NEW_LINE, "white", LEVEL);
    playMove("e2e4");
    resign();
    await vi.runAllTimersAsync();
    playMove("d2d4");
    expect(moves()).toEqual(["e2e4"]);
  });

  it("remembers who gave up", () => {
    startGame(NEW_LINE, "black", LEVEL);
    resign();
    expect(currentGame.get()?.resigned).toBe("black");
  });

  it("says why there is no answer", async () => {
    vi.spyOn(backend, "opponentMove").mockRejectedValue("Stockfish is missing.");
    startGame(NEW_LINE, "white", LEVEL);
    playMove("e2e4");
    await vi.runAllTimersAsync();
    expect(currentGame.get()?.error).toBe("Stockfish is missing.");
  });
});

describe("a game against a friend", () => {
  it("lets both of them move, without Stockfish", async () => {
    const answer = vi.spyOn(backend, "opponentMove").mockResolvedValue("e7e5");
    startGame(NEW_LINE, "white", null);
    playMove("e2e4");
    playMove("c7c5");
    playMove("g1f3");
    await vi.runAllTimersAsync();
    expect(moves()).toEqual(["e2e4", "c7c5", "g1f3"]);
    expect(answer).not.toHaveBeenCalled();
    expect([...(currentGame.get()?.judgements.keys() ?? [])]).toEqual([1, 2, 3]);
  });

  it("takes back one move at a time", () => {
    startGame(NEW_LINE, "white", null);
    playMove("e2e4");
    playMove("c7c5");
    takeBack();
    expect(moves()).toEqual(["e2e4"]);
    const game = currentGame.get();
    expect(game && turnOf(game)).toBe("black");
  });

  it("is given up by the one who is to move", () => {
    startGame(NEW_LINE, "white", null);
    playMove("e2e4");
    resign();
    expect(currentGame.get()?.resigned).toBe("black");
    playMove("c7c5");
    expect(moves()).toEqual(["e2e4"]);
  });
});
