import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { START_FEN } from "../lib/chess.ts";
import { Board } from "./board.tsx";
import { arrowPath, cellOf, squareIn } from "./geometry.ts";
import { place } from "./placement.ts";

afterEach(cleanup);

const AFTER_E4 = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1";

test("squares and places on the screen belong together", () => {
  expect(cellOf("a1", "white")).toEqual({ x: 0, y: 7 });
  expect(cellOf("a1", "black")).toEqual({ x: 7, y: 0 });
  for (const side of ["white", "black"] as const) {
    expect(squareIn(cellOf("g5", side), side)).toBe("g5");
  }
  expect(squareIn({ x: 8.2, y: 3 }, "white")).toBeNull();
  expect(squareIn({ x: -0.1, y: 3 }, "white")).toBeNull();
});

test("only knight moves have a corner", () => {
  const shape = { gap: 0, head: 0.5, wing: 0.25 };
  const knight = arrowPath({ x: 0, y: 2 }, { x: 1, y: 0 }, shape);
  expect(knight.shaft).toBe("M0 2L0 0L0.5 0");
  expect(knight.head).toBe("M1 0L0.5 0.25L0.5 -0.25Z");
  expect(arrowPath({ x: 0, y: 0 }, { x: 3, y: 3 }, shape).shaft).not.toMatch(/L.*L/);
});

test("pieces keep their identity while they move", () => {
  const before = place(START_FEN, []);
  const after = place(AFTER_E4, before);
  const pawn = before.find(({ square }) => square === "e2");
  expect(after).toHaveLength(32);
  expect(after.find(({ square }) => square === "e4")?.id).toBe(pawn?.id);
  expect(after.map(({ id }) => id)).toEqual(before.map(({ id }) => id));
});

test("castling moves both pieces, and captures remove one", () => {
  const before = place("4k3/8/8/8/8/8/8/4K2R w K - 0 1", []);
  const after = place("4k3/8/8/8/8/8/8/5RK1 b - - 1 1", before);
  const ids = (pieces: typeof before) => pieces.map(({ id }) => id).sort();
  expect(ids(after)).toEqual(ids(before));
  const taken = place(
    "4k3/8/8/8/8/8/8/5RK1 b - - 1 1",
    place("4k3/8/8/8/8/8/5r2/5RK1 w - - 1 1", []),
  );
  expect(taken).toHaveLength(3);
});

function press(square: string) {
  const button = screen.getByRole("button", { name: new RegExp(`^${square},`) });
  // Keyboards and screen readers send clicks without a pointer.
  fireEvent.click(button, { detail: 0 });
}

test("a move can be made without a pointer", () => {
  const onMove = vi.fn();
  render(
    <Board
      fen={START_FEN}
      orientation="white"
      label="Board"
      movable="white"
      onMove={onMove}
    />,
  );
  press("e2");
  expect(screen.getByRole("button", { name: "e2, white pawn" }).ariaPressed).toBe(
    "true",
  );
  press("e5");
  expect(onMove).not.toHaveBeenCalled();
  press("g1");
  press("f3");
  expect(onMove).toHaveBeenCalledExactlyOnceWith("g1f3");
});

test("the other side cannot be moved", () => {
  const onMove = vi.fn();
  render(
    <Board
      fen={AFTER_E4}
      orientation="white"
      label="Board"
      movable="white"
      onMove={onMove}
    />,
  );
  press("e7");
  press("e5");
  press("d2");
  press("d4");
  expect(onMove).not.toHaveBeenCalled();
});

test("a pawn on the last rank asks what it should become", () => {
  const onMove = vi.fn();
  const fen = "7k/P7/8/8/8/8/8/K7 w - - 0 1";
  render(
    <Board
      fen={fen}
      orientation="white"
      label="Board"
      movable="white"
      onMove={onMove}
    />,
  );
  press("a7");
  press("a8");
  expect(onMove).not.toHaveBeenCalled();
  act(() => {
    screen.getByRole("button", { name: "knight" }).click();
  });
  expect(onMove).toHaveBeenCalledExactlyOnceWith("a7a8n");
});
