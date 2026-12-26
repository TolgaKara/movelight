<img src="src-tauri/icons/128x128@2x.png" width="96" height="96" alt="">

# Movelight

Movelight is a chess trainer for your computer that lights up your next move. A green
arrow shows where to go, a road sign says why, and a counter tells you how far it is to
checkmate. Follow the signs until you know the way yourself.

![Légal's trap in Movelight: a green arrow shows Bxf7+, and the sign counts two moves to checkmate](docs/play.png)

## What you can do

**Play with signposts.** Stockfish 19 plays against you on twelve levels, from first steps
to full strength. The sign shows the best move, what it does and your chances. Let it help
always, only when you ask, or never.

| 👉   | 🎯     | ⚔️      | 🛡️     | ⚡    | 🏰     | 🚀        | 🏁        |
| ---- | ------ | ------- | ------ | ----- | ------ | --------- | --------- |
| move | attack | capture | defend | check | castle | promotion | checkmate |

**Play with a friend.** Two people, one board. The signs are there for both of you, so
nobody has to know the way beforehand.

**Learn openings from strong players.** See what players rated 2200 and higher chose in
more than 260,000 tournament games, find any of 3,865 named openings, and replay model
games. Then practise a line, first with arrows and later from memory.

**Solve tactics.** More than 4 million puzzles cover 63 themes and adapt to your rating.
What went wrong comes back until you solve it.

**Know your checkmates.** Train 19 famous patterns with thousands of puzzles each, and
five endgames against the bare king.

**Fix your own mistakes.** Import your finished games from Lichess or Chess.com. Stockfish
finds the moments that cost you points, and Movelight turns them into exercises.

**Run a Lichess bot.** Let Stockfish play on Lichess through the official bot API. This
needs an account of its own with the title BOT, which you connect in the settings.

| Openings                                                                                                            | Review                                                                                              | Checkmates                                                                               |
| ------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------- |
| ![The Italian Game with the most popular replies, their results and model games by grandmasters](docs/openings.png) | ![A reviewed game with its course, the accuracy of both players and a better move](docs/review.png) | ![Small boards with checkmate patterns, such as the smothered mate](docs/checkmates.png) |

## Fair play

Movelight is for training. It does not look at your screen or your browser, and it imports
only games that are over. Against a person, its signs belong on the table: play on one
screen, where both of you see them. Using an engine in secret is cheating and breaks the
rules of every chess site. Train here, then win on your own.

## Install it

There is no ready-made download yet, but it takes only a few commands to build Movelight.
You need [Rust](https://rustup.rs) 1.90, [Node.js](https://nodejs.org) 22.18 and
[pnpm](https://pnpm.io) 9 or newer, and the
[system packages for Tauri](https://v2.tauri.app/start/prerequisites/).

```sh
git clone https://github.com/TolgaKara/movelight.git
cd movelight
pnpm install
pnpm setup:engine
pnpm setup:data
pnpm build
```

`setup:engine` downloads Stockfish for your computer. `setup:data` downloads about 1 GB
from Lichess, turns it into 350 MB of training data and removes the downloads again. The
finished application is in `target/release/bundle` and takes up 440 MB.

Move it to where you keep your applications. After that, `cargo clean` removes the
`target` folder, which holds several gigabytes of files that only the build needs.

Movelight is developed on a Mac with Apple silicon. It should also run on Windows and
Linux, but nobody has tried that yet.

## Work on it

| Command            | What it does                                                                      |
| ------------------ | --------------------------------------------------------------------------------- |
| `pnpm dev`         | Starts Movelight and reloads it after every change                                |
| `pnpm test`        | Tests the interface and the chess logic                                           |
| `pnpm test:engine` | Tests with the real engine and the real training data                             |
| `pnpm test:e2e`    | Clicks through the whole application (`pnpm exec playwright install webkit` once) |
| `pnpm test:window` | Wins an endgame in the real window, which stays invisible, and listens to it      |
| `pnpm lint`        | Checks the code with ESLint and Clippy                                            |
| `pnpm typecheck`   | Checks the types                                                                  |
| `pnpm format`      | Formats everything                                                                |

- `crates/core` is the part that knows chess: engine, coach, review, openings, puzzles,
  import, bot and progress. It does not know about windows.
- `crates/data-builder` turns the downloads from Lichess into two SQLite files.
- `src-tauri` is the window and the commands that the interface can call.
- `src` is the interface, written in React and TypeScript.
- `e2e` holds the tests that use everything together.

Your progress is stored only on your computer. Movelight goes online when you import games
or connect a bot, and at no other time.

## Credits

Movelight stands on the work of the [Stockfish](https://stockfishchess.org) team and of
[Lichess](https://lichess.org), which gives its data away for free. The pieces are
[Chessnut](https://github.com/LexLuengas/chessnut-pieces) by Alexis Luengas, the typeface
is [Overpass](https://github.com/RedHatOfficial/Overpass).

The code is available under the [MIT licence](LICENSE). Engine, data, pieces and typeface
have licences of their own, which are listed in [THIRD_PARTY.md](THIRD_PARTY.md).

This repository began in 2018 as a Selenium script that looked up moves in a table of
games. Movelight replaces it completely.
