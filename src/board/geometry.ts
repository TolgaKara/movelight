// Where things are on the screen. One unit is the width of a square.

import type { Square } from "../lib/chess.ts";
import type { Side } from "../lib/types.ts";

export interface Point {
  x: number;
  y: number;
}

/** Column and row of a square as the player sees it, counted from the top left. */
export function cellOf(square: Square, orientation: Side): Point {
  const file = square.charCodeAt(0) - 97;
  const rank = Number(square[1]) - 1;
  return orientation === "white" ? { x: file, y: 7 - rank } : { x: 7 - file, y: rank };
}

export function squareIn({ x, y }: Point, orientation: Side): Square | null {
  if (x < 0 || y < 0 || x >= 8 || y >= 8) return null;
  const column = Math.floor(x);
  const row = Math.floor(y);
  const file = orientation === "white" ? column : 7 - column;
  const rank = orientation === "white" ? 8 - row : row + 1;
  return `${String.fromCharCode(97 + file)}${rank}` as Square;
}

/** Moves an element that is as wide as a square. */
export function translate({ x, y }: Point): string {
  return `translate(${x * 100}%, ${y * 100}%)`;
}

export interface ArrowShape {
  /** Free space between the starting point and the shaft. */
  gap: number;
  /** Length and half the width of the head. */
  head: number;
  wing: number;
}

export interface ArrowPath {
  shaft: string;
  head: string;
}

/** An arrow between two points. Knight moves get a corner, like the move itself. */
export function arrowPath(from: Point, to: Point, shape: ArrowShape): ArrowPath {
  const across = Math.abs(to.x - from.x);
  const along = Math.abs(to.y - from.y);
  const bent = across > 0 && along > 0 && Math.abs(across - along) > 1e-6;
  const corner = across > along ? { x: to.x, y: from.y } : { x: from.x, y: to.y };
  const outward = direction(from, bent ? corner : to);
  const inward = direction(bent ? corner : from, to);
  const tail = move(from, outward, shape.gap);
  const neck = move(to, inward, -shape.head);
  const side = { x: -inward.y, y: inward.x };
  const points = bent ? [tail, corner, neck] : [tail, neck];
  const triangle = [to, move(neck, side, shape.wing), move(neck, side, -shape.wing)];
  return { shaft: `M${path(points)}`, head: `M${path(triangle)}Z` };
}

function direction(from: Point, to: Point): Point {
  const length = Math.hypot(to.x - from.x, to.y - from.y) || 1;
  return { x: (to.x - from.x) / length, y: (to.y - from.y) / length };
}

function move(point: Point, along: Point, distance: number): Point {
  return { x: point.x + along.x * distance, y: point.y + along.y * distance };
}

function path(points: Point[]): string {
  const short = (value: number) => String(Number(value.toFixed(3)));
  return points.map(({ x, y }) => `${short(x)} ${short(y)}`).join("L");
}
