// Everything the interface asks of the Rust side.

import { invoke } from "@tauri-apps/api/core";
import { listen as listenToTauri } from "@tauri-apps/api/event";
import { openUrl } from "@tauri-apps/plugin-opener";

import { bridge } from "./bridge.ts";
import type { Line } from "./chess.ts";
import type {
  AdviceEvent,
  AdviceRequest,
  Answered,
  BookPage,
  BotEvent,
  BotRules,
  BotStatus,
  CardKind,
  DueCard,
  Ending,
  GameFilter,
  GameRecord,
  GameSummary,
  ImportProgress,
  Judgement,
  MasterGameMoves,
  MistakeCard,
  OnlineBot,
  OpeningLine,
  OpeningResult,
  Overview,
  Progress,
  Puzzle,
  Review,
  ReviewProgress,
  Settings,
  Site,
  Theme,
  ThemeResult,
} from "./types.ts";

export interface Events {
  advice: AdviceEvent;
  bot: BotEvent;
  import: ImportProgress;
  review: ReviewProgress;
}

export interface Transport {
  call: (command: string, input: Record<string, unknown>) => Promise<unknown>;
  listen: (name: string, handler: (payload: unknown) => void) => () => void;
  open: (url: string) => Promise<void>;
}

const tauri: Transport = {
  call: (command, input) => invoke(command, input),
  listen: (name, handler) => {
    const stop = listenToTauri(name, (event) => {
      handler(event.payload);
    });
    return () => {
      void stop.then((unlisten) => {
        unlisten();
      });
    };
  },
  open: (url) => openUrl(url),
};

const transport = import.meta.env.MODE === "bridge" ? bridge : tauri;

async function call<Result>(
  command: string,
  input: Record<string, unknown> = {},
): Promise<Result> {
  return (await transport.call(command, input)) as Result;
}

const position = (line: Line) => ({ startFen: line.start, moves: line.moves });

export const backend = {
  overview: () => call<Overview>("overview"),
  saveSettings: (settings: Settings) => call<null>("save_settings", { settings }),

  askCoach: (question: AdviceRequest) => call<null>("ask_coach", { question }),
  stopCoach: () => call<null>("stop_coach"),
  newGame: () => call<null>("new_game"),
  opponentMove: (line: Line, level: number) =>
    call<string>("opponent_move", { ...position(line), level }),
  /** Judges a move that follows after the line. */
  judgeMove: (line: Line, played: string) =>
    call<Judgement>("judge_move", { ...position(line), played }),

  bookPage: (moves: readonly string[]) => call<BookPage>("book_page", { moves }),
  findOpenings: (text: string) => call<OpeningLine[]>("find_openings", { text }),
  openingLine: (id: number) => call<OpeningLine>("opening_line", { id }),
  masterGame: (id: number) => call<MasterGameMoves>("master_game", { id }),

  themes: () => call<Theme[]>("themes"),
  themeResults: () => call<ThemeResult[]>("theme_results"),
  nextPuzzle: (theme: string, offset: number) =>
    call<Puzzle>("next_puzzle", { theme, offset }),
  puzzle: (name: string) => call<Puzzle>("puzzle", { name }),
  answerPuzzle: (name: string, solved: boolean, millis: number) =>
    call<Answered | null>("answer_puzzle", { name, solved, millis }),
  nextDue: (kind: CardKind) => call<DueCard | null>("next_due", { kind }),
  answerCard: (kind: CardKind, subject: string, correct: boolean) =>
    call<null>("answer_card", { kind, subject, correct }),
  startEnding: (ending: Ending) => call<string>("start_ending", { ending }),
  finishEnding: (ending: Ending, won: boolean, moves: number) =>
    call<null>("finish_ending", { ending, won, moves }),
  progress: () => call<Progress>("progress"),

  importGames: (site: Site, player: string, limit: number) =>
    call<number>("import_games", { site, player, limit }),
  games: (filter: GameFilter) => call<GameSummary[]>("games", { filter }),
  game: (id: number) => call<GameRecord>("game", { id }),
  unreviewedGames: (limit: number) => call<number[]>("unreviewed_games", { limit }),
  reviewGame: (id: number) => call<Review>("review_game", { id }),
  mistake: (id: number) => call<MistakeCard>("mistake", { id }),
  openingResults: () => call<OpeningResult[]>("opening_results"),

  botStatus: () => call<BotStatus>("bot_status"),
  botSignIn: (token: string) => call<string>("bot_sign_in", { token }),
  botSignOut: () => call<null>("bot_sign_out"),
  botStart: (rules: BotRules) => call<null>("bot_start", { rules }),
  botStop: () => call<null>("bot_stop"),
  botOpponents: () => call<OnlineBot[]>("bot_opponents"),
  botChallenge: (
    opponent: string,
    minutes: number,
    increment: number,
    rated: boolean,
  ) => call<null>("bot_challenge", { opponent, minutes, increment, rated }),

  openUrl: (url: string) => transport.open(url),
};

/** Returns a function that ends the subscription. */
export function listen<Name extends keyof Events>(
  name: Name,
  handler: (payload: Events[Name]) => void,
): () => void {
  return transport.listen(name, (payload) => {
    handler(payload as Events[Name]);
  });
}

/** Rust sends its messages as plain text. */
export function messageOf(error: unknown): string {
  if (typeof error === "string") return error;
  return error instanceof Error ? error.message : "Something unexpected happened.";
}
