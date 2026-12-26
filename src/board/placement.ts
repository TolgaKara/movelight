import type { Square } from "../lib/chess.ts";

/** A piece on the board. It keeps its `id` while it moves, so that it can glide. */
export interface Placed {
  id: number;
  /** Colour and kind, such as `wN`. */
  piece: string;
  square: Square;
}

/** Turns one position into the next and moves as few pieces as possible. */
export function place(fen: string, before: readonly Placed[]): Placed[] {
  const wanted = parse(fen);
  const kept: Placed[] = [];
  const free: Placed[] = [];
  for (const placed of before) {
    if (wanted.get(placed.square) === placed.piece) {
      kept.push(placed);
      wanted.delete(placed.square);
    } else {
      free.push(placed);
    }
  }
  let nextId = Math.max(-1, ...before.map(({ id }) => id)) + 1;
  for (const [square, piece] of wanted) {
    const [nearest] = free
      .filter((candidate) => candidate.piece === piece)
      .sort((a, b) => distance(a.square, square) - distance(b.square, square));
    if (nearest) {
      free.splice(free.indexOf(nearest), 1);
      kept.push({ ...nearest, square });
    } else {
      kept.push({ id: nextId, piece, square });
      nextId += 1;
    }
  }
  // React keeps elements in place, and their movement running, if the order is stable.
  return kept.sort((a, b) => a.id - b.id);
}

export function parse(fen: string): Map<Square, string> {
  const pieces = new Map<Square, string>();
  const rows = (fen.split(" ")[0] ?? "").split("/");
  rows.forEach((row, index) => {
    let file = 0;
    for (const letter of row) {
      if (/\d/.test(letter)) {
        file += Number(letter);
        continue;
      }
      const square = `${String.fromCharCode(97 + file)}${8 - index}` as Square;
      const color = letter === letter.toUpperCase() ? "w" : "b";
      pieces.set(square, color + letter.toUpperCase());
      file += 1;
    }
  });
  return pieces;
}

function distance(a: Square, b: Square): number {
  return Math.max(
    Math.abs(a.charCodeAt(0) - b.charCodeAt(0)),
    Math.abs(Number(a[1]) - Number(b[1])),
  );
}
