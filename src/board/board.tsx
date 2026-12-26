import "./board.css";

import {
  type KeyboardEvent,
  memo,
  type PointerEvent,
  type ReactNode,
  useMemo,
  useRef,
  useState,
} from "react";

import { Chess } from "chess.js";

import {
  type Move,
  origin,
  PIECE_NAMES,
  type PieceSymbol,
  sideToMove,
  type Square,
  target,
} from "../lib/chess.ts";
import type { Side } from "../lib/types.ts";
import { drawingOf } from "./drawings.ts";
import { arrowPath, cellOf, type Point, squareIn, translate } from "./geometry.ts";
import { place, type Placed } from "./placement.ts";

export interface Arrow {
  uci: string;
  /** What the arrow stands for decides on its colour. */
  tone: "best" | "other" | "played" | "book";
}

export interface Badge {
  square: Square;
  emoji: string;
}

export interface BoardProps {
  fen: string;
  orientation: Side;
  /** What a screen reader says about the board. */
  label: string;
  /** The move that led to the position, in engine notation. */
  lastMove?: string | null;
  /** Whose pieces the player may move. */
  movable?: Side | null;
  onMove?: (uci: string) => void;
  arrows?: readonly Arrow[];
  badge?: Badge | null;
  /** A square to draw attention to. */
  hint?: Square | null;
}

const PROMOTIONS: PieceSymbol[] = ["q", "n", "r", "b"];
/** Movement in pixels that turns a click into a drag. */
const DRAG_THRESHOLD = 4;
const ARROW_SHAPE = { gap: 0.3, head: 0.42, wing: 0.27 };

interface Drag {
  from: Square;
  element: HTMLElement | null;
  start: Point;
  moving: boolean;
  wasSelected: boolean;
}

export const Board = memo(function Board({
  fen,
  orientation,
  label,
  lastMove = null,
  movable = null,
  onMove,
  arrows = [],
  badge = null,
  hint = null,
}: BoardProps) {
  const [shown, setShown] = useState(() => ({ fen, pieces: place(fen, []) }));
  const [selected, setSelected] = useState<Square | null>(null);
  const [promoting, setPromoting] = useState<Move | null>(null);
  const [focused, setFocused] = useState<Square>("e2");
  const root = useRef<HTMLDivElement>(null);
  const drop = useRef<HTMLDivElement>(null);
  const drag = useRef<Drag | null>(null);

  if (shown.fen !== fen) {
    setShown({ fen, pieces: place(fen, shown.pieces) });
    setSelected(null);
    setPromoting(null);
  }

  const canMove = onMove !== undefined && movable === sideToMove(fen);
  const legal = useMemo(
    () => (canMove ? new Chess(fen).moves({ verbose: true }) : []),
    [canMove, fen],
  );
  const targets = useMemo(
    () =>
      new Set(legal.filter((move) => move.from === selected).map((move) => move.to)),
    [legal, selected],
  );

  /** Returns whether the move was legal. */
  function attempt(from: Square, to: Square): boolean {
    const [move] = legal.filter((one) => one.from === from && one.to === to);
    if (!move) return false;
    setSelected(null);
    if (move.promotion) setPromoting(move);
    else onMove?.(from + to);
    return true;
  }

  function activate(square: Square) {
    setFocused(square);
    if (selected && attempt(selected, square)) return;
    const own = legal.some((move) => move.from === square);
    setSelected(own && square !== selected ? square : null);
  }

  /** The pointer's position in squares. */
  function pointAt(event: PointerEvent): Point {
    const box = root.current?.getBoundingClientRect() ?? new DOMRect(0, 0, 8, 8);
    return {
      x: ((event.clientX - box.left) / box.width) * 8,
      y: ((event.clientY - box.top) / box.height) * 8,
    };
  }

  function begin(event: PointerEvent) {
    if (event.button !== 0 || !event.isPrimary || promoting) return;
    const from = squareIn(pointAt(event), orientation);
    if (!from) return;
    drag.current = {
      from,
      element: legal.some((move) => move.from === from)
        ? (root.current?.querySelector<HTMLElement>(`[data-piece-on="${from}"]`) ??
          null)
        : null,
      start: { x: event.clientX, y: event.clientY },
      moving: false,
      wasSelected: selected === from,
    };
    root.current?.setPointerCapture(event.pointerId);
    if (drag.current.element) setSelected(from);
  }

  function follow(event: PointerEvent) {
    const current = drag.current;
    if (!current?.element) return;
    const { start, element } = current;
    if (!current.moving) {
      const distance = Math.hypot(event.clientX - start.x, event.clientY - start.y);
      if (distance < DRAG_THRESHOLD) return;
      current.moving = true;
      element.dataset.dragged = "";
    }
    const point = pointAt(event);
    element.style.transform = translate({ x: point.x - 0.5, y: point.y - 0.5 });
    const over = squareIn(point, orientation);
    if (drop.current) {
      drop.current.hidden = !over || !targets.has(over);
      if (over) drop.current.style.transform = translate(cellOf(over, orientation));
    }
  }

  function finish(event: PointerEvent) {
    const current = drag.current;
    drag.current = null;
    if (drop.current) drop.current.hidden = true;
    if (!current) return;
    const over = squareIn(pointAt(event), orientation);
    if (!current.moving) {
      // An ordinary click. A piece that was already selected is released again.
      if (over !== current.from) return;
      if (!current.element) activate(current.from);
      else if (current.wasSelected) setSelected(null);
      return;
    }
    const { element, from } = current;
    if (event.type === "pointerup" && over && attempt(from, over)) {
      // The piece is where it belongs already, so it must not glide there.
      requestAnimationFrame(() => {
        requestAnimationFrame(() => {
          delete element?.dataset.dragged;
        });
      });
    } else {
      delete element?.dataset.dragged;
      if (element) element.style.transform = translate(cellOf(from, orientation));
    }
  }

  function steer(event: KeyboardEvent) {
    const step = {
      ArrowLeft: [-1, 0],
      ArrowRight: [1, 0],
      ArrowUp: [0, -1],
      ArrowDown: [0, 1],
    }[event.key];
    if (event.key === "Escape") {
      setSelected(null);
      setPromoting(null);
    }
    if (!step) return;
    event.preventDefault();
    event.stopPropagation();
    const { x, y } = cellOf(focused, orientation);
    const next = squareIn(
      { x: x + (step[0] ?? 0), y: y + (step[1] ?? 0) },
      orientation,
    );
    if (!next) return;
    setFocused(next);
    root.current?.querySelector<HTMLElement>(`[data-square="${next}"]`)?.focus();
  }

  return (
    <div
      ref={root}
      className="board"
      role="group"
      aria-label={label}
      data-movable={canMove || undefined}
      onPointerDown={begin}
      onPointerMove={follow}
      onPointerUp={finish}
      onPointerCancel={finish}
      onKeyDown={steer}
    >
      <Squares
        pieces={shown.pieces}
        orientation={orientation}
        selected={selected}
        targets={targets}
        lastMove={lastMove}
        focused={focused}
        hint={hint}
        onActivate={activate}
      />
      <div ref={drop} className="board-drop" hidden />
      {shown.pieces.map(({ id, piece, square }) => (
        <img
          key={id}
          className="board-piece"
          src={drawingOf(piece)}
          alt=""
          draggable={false}
          data-piece-on={square}
          data-piece={piece}
          style={{ transform: translate(cellOf(square, orientation)) }}
        />
      ))}
      <Arrows arrows={arrows} orientation={orientation} />
      {badge && (
        <span
          key={badge.square + badge.emoji}
          className="board-badge"
          style={{ transform: translate(cellOf(badge.square, orientation)) }}
          aria-hidden
        >
          <span>{badge.emoji}</span>
        </span>
      )}
      {promoting && (
        <Promotion
          move={promoting}
          orientation={orientation}
          onChoose={(piece) => {
            setPromoting(null);
            onMove?.(promoting.from + promoting.to + piece);
          }}
          onCancel={() => {
            setPromoting(null);
          }}
        />
      )}
    </div>
  );
});

interface SquaresProps {
  pieces: readonly Placed[];
  orientation: Side;
  selected: Square | null;
  targets: ReadonlySet<Square>;
  lastMove: string | null;
  focused: Square;
  hint: Square | null;
  onActivate: (square: Square) => void;
}

function Squares({
  pieces,
  orientation,
  selected,
  targets,
  lastMove,
  focused,
  hint,
  onActivate,
}: SquaresProps): ReactNode {
  const occupied = new Map(pieces.map(({ square, piece }) => [square, piece]));
  const played = lastMove ? [origin(lastMove), target(lastMove)] : [];
  return (
    <div className="board-squares">
      {Array.from({ length: 64 }, (_, index) => {
        const column = index % 8;
        const row = Math.floor(index / 8);
        const square = squareIn({ x: column, y: row }, orientation) ?? "a1";
        const piece = occupied.get(square);
        return (
          <button
            key={square}
            type="button"
            className="board-square"
            tabIndex={square === focused ? 0 : -1}
            aria-label={`${square}, ${piece ? nameOf(piece) : "empty"}`}
            aria-pressed={square === selected}
            data-square={square}
            data-shade={(column + row) % 2 === 0 ? "light" : "dark"}
            data-played={played.includes(square) || undefined}
            data-hint={square === hint || undefined}
            data-target={targets.has(square) ? (piece ? "capture" : "move") : undefined}
            onClick={(event) => {
              // Pointers are handled by the board. This is for keyboards and readers.
              if (event.detail === 0) onActivate(square);
            }}
          >
            {column === 0 && <span className="board-rank">{square[1]}</span>}
            {row === 7 && <span className="board-file">{square[0]}</span>}
          </button>
        );
      })}
    </div>
  );
}

function nameOf(piece: string): string {
  const kind = PIECE_NAMES[(piece[1] ?? "p").toLowerCase() as PieceSymbol];
  return `${piece.startsWith("w") ? "white" : "black"} ${kind}`;
}

const Arrows = memo(function Arrows({
  arrows,
  orientation,
}: {
  arrows: readonly Arrow[];
  orientation: Side;
}) {
  const centre = (square: Square) => {
    const { x, y } = cellOf(square, orientation);
    return { x: x + 0.5, y: y + 0.5 };
  };
  // The most important arrow is drawn last, on top of the others.
  return (
    <svg className="board-arrows" viewBox="0 0 8 8" aria-hidden>
      {arrows.toReversed().map(({ uci, tone }) => {
        const path = arrowPath(centre(origin(uci)), centre(target(uci)), ARROW_SHAPE);
        return (
          <g key={uci + tone} className="arrow" data-tone={tone} data-uci={uci}>
            <path className="arrow-edge" d={path.shaft} />
            <path className="arrow-edge" d={path.head} />
            <path className="arrow-shaft" d={path.shaft} />
            <path className="arrow-head" d={path.head} />
          </g>
        );
      })}
    </svg>
  );
});

function Promotion({
  move,
  orientation,
  onChoose,
  onCancel,
}: {
  move: Move;
  orientation: Side;
  onChoose: (piece: PieceSymbol) => void;
  onCancel: () => void;
}) {
  const { x, y } = cellOf(move.to, orientation);
  return (
    <div
      className="promotion"
      role="group"
      aria-label="Promote to"
      onPointerDown={(event) => {
        event.stopPropagation();
        if (event.target === event.currentTarget) onCancel();
      }}
    >
      {PROMOTIONS.map((piece, index) => (
        <button
          key={piece}
          type="button"
          autoFocus={index === 0}
          aria-label={PIECE_NAMES[piece]}
          style={{ transform: translate({ x, y: y === 0 ? index : 7 - index }) }}
          onClick={() => {
            onChoose(piece);
          }}
        >
          <img src={drawingOf(move.color + piece.toUpperCase())} alt="" />
        </button>
      ))}
    </div>
  );
}
