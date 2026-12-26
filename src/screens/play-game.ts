// A game against Stockfish, or against a friend at the same screen. It lives outside of the
// screen, so it survives a look at the other screens.

import { backend, messageOf } from "../lib/backend.ts";
import { endingOf, type Line, other, sideToMove } from "../lib/chess.ts";
import { createStore } from "../lib/store.ts";
import type { Judgement, Side } from "../lib/types.ts";

export interface Game {
  line: Line;
  /** The player's colour. With a friend, only where the board starts out. */
  side: Side;
  /** How strong Stockfish plays, or nothing if a friend plays. */
  level: number | null;
  /** By the number of the move, counted from 1. */
  judgements: ReadonlyMap<number, Judgement>;
  /** Who gave up. */
  resigned: Side | null;
  error: string | null;
}

export const currentGame = createStore<Game | null>(null);

/** An answer without any delay would feel like a slap. */
const SHORTEST_THOUGHT = 450;

export function startGame(line: Line, side: Side, level: number | null): void {
  const game = {
    line,
    side,
    level,
    judgements: new Map(),
    resigned: null,
    error: null,
  };
  currentGame.set(() => game);
  void backend.newGame();
  void answer();
}

export function turnOf({ line }: Game): Side {
  const first = sideToMove(line.start);
  return line.moves.length % 2 === 0 ? first : other(first);
}

/** Whether somebody at this screen is to move. With a friend, that is always so. */
export function isPlayersTurn(game: Game): boolean {
  return game.level === null || turnOf(game) === game.side;
}

export function playMove(uci: string): void {
  const game = currentGame.get();
  if (!game || !isPlayersTurn(game) || isOver(game)) return;
  append(game, uci);
  void judge(game, uci);
  void answer();
}

/** Goes back to the last decision of a person. */
export function takeBack(): void {
  currentGame.set((game) => {
    if (!game) return null;
    const answered = game.level !== null && isPlayersTurn(game);
    const count = game.line.moves.length - (answered ? 2 : 1);
    if (count < 0) return game;
    const judgements = [...game.judgements].filter(([ply]) => ply <= count);
    return {
      ...game,
      line: { ...game.line, moves: game.line.moves.slice(0, count) },
      judgements: new Map(judgements),
      resigned: null,
      error: null,
    };
  });
  // Playing Black, the first move belongs to the opponent.
  void answer();
}

export function resign(): void {
  currentGame.set(
    (game) =>
      game && { ...game, resigned: game.level === null ? turnOf(game) : game.side },
  );
}

export function isOver(game: Game): boolean {
  return game.resigned !== null || endingOf(game.line) !== null;
}

function append(game: Game, uci: string): void {
  const line = { ...game.line, moves: [...game.line.moves, uci] };
  currentGame.set(() => ({ ...game, line, error: null }));
}

/** Lets Stockfish move if it is its turn. */
export async function answer(): Promise<void> {
  const game = currentGame.get();
  if (!game || game.level === null || isPlayersTurn(game) || isOver(game)) return;
  // The player may take back a move or start over in the meantime.
  const isCurrent = () => currentGame.get()?.line === game.line;
  try {
    const [uci] = await Promise.all([
      backend.opponentMove(game.line, game.level),
      new Promise((resolve) => setTimeout(resolve, SHORTEST_THOUGHT)),
    ]);
    const now = currentGame.get();
    if (now && isCurrent() && !now.resigned) append(now, uci);
  } catch (error) {
    if (isCurrent()) {
      currentGame.set((now) => now && { ...now, error: messageOf(error) });
    }
  }
}

async function judge({ line }: Game, uci: string): Promise<void> {
  try {
    const judgement = await backend.judgeMove(line, uci);
    const ply = line.moves.length + 1;
    currentGame.set((game) => {
      const played = [...line.moves, uci].join();
      if (game?.line.moves.slice(0, ply).join() !== played) return game;
      return { ...game, judgements: new Map(game.judgements).set(ply, judgement) };
    });
  } catch {
    // The game goes on without a comment on this move.
  }
}
