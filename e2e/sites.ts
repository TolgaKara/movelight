// A small server that answers like Lichess and Chess.com. The tests never connect to the
// real sites.

import { createServer, type IncomingMessage, type ServerResponse } from "node:http";
import type { AddressInfo } from "node:net";

import { Chess } from "chess.js";

import games from "./games.json" with { type: "json" };

export const PLAYER = "learner";
const BOT = { id: "movelight-bot", name: "movelight-bot", title: "BOT", rating: 2710 };
const RIVAL = { id: "rival-bot", name: "rival-bot", title: "BOT", rating: 2650 };
const DAY = 86_400;

export interface Sites {
  address: string;
  /** What the bot has sent, such as `accept game1`. */
  calls: string[];
  /** Sends an event to the bot. */
  send: (event: unknown) => void;
  stop: () => void;
}

export async function startSites(): Promise<Sites> {
  const calls: string[] = [];
  let events: ServerResponse | undefined;
  let game: ServerResponse | undefined;
  const chess = new Chess();
  const send = (event: unknown) => {
    events?.write(`${JSON.stringify(event)}\n`);
  };

  const state = (status = "started", winner?: string) => ({
    type: "gameState",
    moves: chess
      .history({ verbose: true })
      .map((move) => move.lan)
      .join(" "),
    // With so little time, the engine answers at once.
    wtime: 12_000,
    btime: 11_000,
    winc: 0,
    binc: 0,
    status,
    ...(winner && { winner }),
  });

  /** The rival answers with the first legal move and gives up after three moves. */
  function play(uci: string) {
    chess.move({
      from: uci.slice(0, 2),
      to: uci.slice(2, 4),
      promotion: uci[4] ?? "q",
    });
    game?.write(`${JSON.stringify(state())}\n`);
    if (chess.history().length >= 6) {
      game?.end(`${JSON.stringify(state("resign", "white"))}\n`);
      return;
    }
    setTimeout(() => {
      chess.move(chess.moves()[0] ?? "");
      game?.write(`${JSON.stringify(state())}\n`);
    }, 300);
  }

  function answer(request: IncomingMessage, response: ServerResponse) {
    const url = new URL(request.url ?? "/", "http://localhost");
    const path = url.pathname;
    const json = (value: unknown, status = 200) => {
      response.writeHead(status, { "content-type": "application/json" });
      response.end(JSON.stringify(value));
    };
    const lines = (values: unknown[]) => {
      response.writeHead(200, { "content-type": "application/x-ndjson" });
      for (const value of values) response.write(`${JSON.stringify(value)}\n`);
    };

    if (path === `/api/games/user/${PLAYER}`) {
      const since = Number(url.searchParams.get("since") ?? 0);
      const newest = Number(url.searchParams.get("max"));
      lines(
        lichessGames()
          .filter((one) => one.lastMoveAt >= since)
          .slice(0, newest),
      );
      response.end();
    } else if (path === `/pub/player/${PLAYER}/games/archives`) {
      json({ archives: ["https://api.example/games/2026/12"] });
    } else if (path === `/pub/player/${PLAYER}/games/2026/12`) {
      json({ games: chessComGames() });
    } else if (path === "/api/account") {
      const token = request.headers.authorization;
      if (token === "Bearer lip_bot") json({ ...BOT, username: BOT.name });
      else if (token === "Bearer lip_person") json({ id: "me", username: "Me" });
      else json({ error: "No such token" }, 401);
    } else if (path === "/api/stream/event") {
      events = response;
      lines([]);
      response.write("\n");
    } else if (path === "/api/bot/online") {
      lines([
        { ...RIVAL, username: RIVAL.name, perfs: { blitz: { rating: 2650 } } },
        { id: "calm-bot", username: "calm-bot", perfs: { blitz: { rating: 1810 } } },
      ]);
      response.end();
    } else if (path.startsWith("/api/challenge/")) {
      const [, , , id, action = "create"] = path.split("/");
      calls.push(`${action} ${id ?? ""}`);
      json({ ok: true });
      if (action === "accept" || action === "create") {
        send({ type: "gameStart", game: { gameId: "game1" } });
      }
    } else if (path === "/api/bot/game/stream/game1") {
      game = response;
      lines([
        {
          type: "gameFull",
          id: "game1",
          initialFen: "startpos",
          white: BOT,
          black: RIVAL,
          state: state(),
        },
      ]);
    } else if (path.startsWith("/api/bot/game/game1/move/")) {
      const uci = path.split("/").at(-1) ?? "";
      calls.push(`move ${uci}`);
      json({ ok: true });
      play(uci);
    } else {
      json({ error: "Not found" }, 404);
    }
  }

  const server = createServer(answer);
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  const { port } = server.address() as AddressInfo;
  return {
    address: `http://127.0.0.1:${port}`,
    calls,
    send,
    stop: () => {
      server.closeAllConnections();
      server.close();
    },
  };
}

/** The player has White in every other game. The newest game comes first. */
function lichessGames() {
  return games.map((game, index) => {
    const learner = { user: { name: PLAYER, id: PLAYER }, rating: 1212 - index * 3 };
    const opponent = {
      user: { name: game.opponent, id: game.opponent.toLowerCase() },
      rating: 1180 + ((index * 37) % 90),
    };
    const [white, black] = index % 2 === 0 ? [learner, opponent] : [opponent, learner];
    return {
      id: `lichess${index}`,
      variant: "standard",
      speed: index % 3 === 0 ? "rapid" : "blitz",
      status: game.status,
      lastMoveAt: (1_797_200_000 - index * DAY * 0.6) * 1000,
      ...(game.winner && { winner: game.winner }),
      players: { white, black },
      moves: game.moves,
    };
  });
}

function chessComGames() {
  return games.slice(0, 5).map((game, index) => {
    const chess = new Chess();
    for (const san of game.moves.split(" ")) chess.move(san);
    const result = (side: string) =>
      game.winner === null ? "agreed" : game.winner === side ? "win" : "checkmated";
    const [white, black] =
      index % 2 === 0 ? ["Learner", game.opponent] : [game.opponent, "Learner"];
    return {
      url: `https://www.chess.com/game/live/${index}`,
      uuid: `chesscom${index}`,
      pgn: chess.pgn(),
      end_time: 1_797_100_000 - index * DAY,
      time_class: "rapid",
      rules: "chess",
      white: { username: white, rating: 1100, result: result("white") },
      black: { username: black, rating: 1090, result: result("black") },
    };
  });
}
