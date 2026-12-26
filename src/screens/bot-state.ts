// The bot keeps playing while the player looks at other screens, so what it reports is
// collected here.

import { backend, listen, messageOf } from "../lib/backend.ts";
import { createStore } from "../lib/store.ts";
import type { BotEvent, BotGame, BotRules } from "../lib/types.ts";

export interface BotState {
  /** Unknown until the backend has answered. */
  known: boolean;
  /** The name of the connected account. */
  name: string | null;
  playing: boolean;
  /** Set after "Stop", because the bot still finishes its game. */
  stopping: boolean;
  game: BotGame | null;
  /** The newest message first. */
  log: { id: number; text: string }[];
  error: string | null;
}

const LOG_LENGTH = 30;

export const botState = createStore<BotState>({
  known: false,
  name: null,
  playing: false,
  stopping: false,
  game: null,
  log: [],
  error: null,
});

function note(state: BotState, text: string): BotState {
  const id = (state.log[0]?.id ?? 0) + 1;
  return { ...state, log: [{ id, text }, ...state.log].slice(0, LOG_LENGTH) };
}

export function follow(state: BotState, event: BotEvent): BotState {
  switch (event.type) {
    case "waiting":
      return note(state, "Connected to Lichess. Waiting for challenges.");
    case "challenge":
      return note(
        state,
        event.accepted
          ? `Accepted the challenge of ${event.from}.`
          : `Declined the challenge of ${event.from}.`,
      );
    case "declined":
      return note(state, `${event.by} did not want to play.`);
    case "game": {
      const isNew = state.game?.id !== event.id;
      const next = { ...state, game: event };
      if (event.ended !== null) return note(next, resultOf(event));
      return isNew ? note(next, `Started a game against ${event.opponent}.`) : next;
    }
    case "trouble":
      return note(state, event.message);
    case "reconnecting":
      return note(state, `Connection lost. Next attempt in ${event.seconds} seconds.`);
    case "stopped":
      return {
        ...note(state, "The bot has stopped."),
        playing: false,
        stopping: false,
        error: event.message,
      };
  }
}

export function resultOf(game: BotGame): string {
  if (game.ended === "aborted") {
    return `The game against ${game.opponent} was cancelled.`;
  }
  if (game.winner === null) return `Draw against ${game.opponent}.`;
  return game.winner === game.side
    ? `Won against ${game.opponent}.`
    : `Lost against ${game.opponent}.`;
}

/** Called once, when the application starts. */
export function watchBot(): () => void {
  return listen("bot", (event) => {
    botState.set((state) => follow(state, event));
  });
}

/** Runs a command and shows its message if it fails. */
async function attempt(action: () => Promise<Partial<BotState>>): Promise<void> {
  try {
    const change = await action();
    botState.set((state) => ({ ...state, error: null, ...change }));
  } catch (error) {
    botState.set((state) => ({ ...state, known: true, error: messageOf(error) }));
  }
}

export function loadStatus(): Promise<void> {
  return attempt(async () => ({ ...(await backend.botStatus()), known: true }));
}

export function signIn(token: string): Promise<void> {
  return attempt(async () => ({ name: await backend.botSignIn(token) }));
}

export function signOut(): Promise<void> {
  return attempt(async () => {
    await backend.botSignOut();
    return { name: null, playing: false };
  });
}

export function start(rules: BotRules): Promise<void> {
  return attempt(async () => {
    await backend.botStart(rules);
    return { playing: true, stopping: false };
  });
}

export function stop(): Promise<void> {
  return attempt(async () => {
    await backend.botStop();
    return { stopping: true };
  });
}

export function challenge(
  opponent: string,
  minutes: number,
  increment: number,
  rated: boolean,
): Promise<void> {
  return attempt(async () => {
    await backend.botChallenge(opponent, minutes, increment, rated);
    botState.set((state) => note(state, `Challenged ${opponent}.`));
    return {};
  });
}
