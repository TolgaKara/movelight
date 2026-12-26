# Work by others

The code of Movelight is available under the MIT licence. The application also contains
the following parts, which keep their own licences. The full texts for Stockfish, the
pieces and the typefaces are in the `licenses` folder of the application.

## Stockfish 19

- By the [Stockfish developers](https://github.com/official-stockfish/Stockfish/blob/sf_19/AUTHORS)
- Licence: [GNU General Public License 3](https://www.gnu.org/licenses/gpl-3.0.html)
- Source code: <https://github.com/official-stockfish/Stockfish/tree/sf_19>

Movelight starts Stockfish as a separate program and talks to it over its text interface.
The program is the unchanged official release. On Macs with Apple silicon, the part for
Intel processors is left out.

## Tournament games

- From the [Lichess broadcasts](https://database.lichess.org/#broadcasts)
- Licence: [Creative Commons Attribution-ShareAlike 4.0](https://creativecommons.org/licenses/by-sa/4.0/)

The file `book.db` is made from these games. It contains only games in which both players
had a rating of 2200 or more, without comments and clocks, and without the games of
engines. The results are also counted for each position. `book.db` is available under the
same licence, Creative Commons Attribution-ShareAlike 4.0.

## Puzzles

- From the [Lichess puzzle database](https://database.lichess.org/#puzzles)
- Licence: [Creative Commons CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/)

## Opening names

- From [lichess-org/chess-openings](https://github.com/lichess-org/chess-openings)
- Licence: [Creative Commons CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/)

## Chess pieces

- [Chessnut](https://github.com/LexLuengas/chessnut-pieces), copyright 2015 Alexis Luengas
- Licence: [Apache License 2.0](https://www.apache.org/licenses/LICENSE-2.0)

The drawings in `src/board/pieces` are unchanged.

## Typefaces

- [Overpass and Overpass Mono](https://github.com/RedHatOfficial/Overpass), copyright 2021
  The Overpass Project Authors
- Licence: [SIL Open Font License 1.1](https://openfontlicense.org)

## Libraries

Movelight uses Tauri, React, chess.js, cozy-chess, SQLite and many smaller libraries.
`Cargo.lock` and `pnpm-lock.yaml` list all of them with their exact versions.
