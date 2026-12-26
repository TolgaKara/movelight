import "./sign.css";

import type { ReactNode } from "react";

import { type ArrowPath, arrowPath, cellOf } from "../board/geometry.ts";
import { origin, target } from "../lib/chess.ts";
import type { Side } from "../lib/types.ts";

/** Colours mean what they mean on the road. */
export type Tone = "guide" | "warning" | "stop" | "info" | "culture";

export interface Distance {
  label: string;
  value: string;
}

export interface SignProps {
  tone?: Tone;
  /** Usually a `Direction`. */
  glyph?: ReactNode;
  emoji?: string | undefined;
  title: ReactNode;
  text?: ReactNode;
  distances?: readonly Distance[];
  /** Buttons at the bottom. */
  children?: ReactNode;
}

export function Sign({
  tone = "guide",
  glyph,
  emoji,
  title,
  text,
  distances = [],
  children,
}: SignProps) {
  return (
    <section className="sign" data-tone={tone}>
      <div className="sign-legend" role="status">
        {glyph}
        <div className="sign-words">
          <h2 className="sign-title">
            {title}
            {emoji && <span className="sign-emoji">{emoji}</span>}
          </h2>
          {text && <p className="sign-text">{text}</p>}
        </div>
      </div>
      {distances.length > 0 && (
        <dl className="sign-distances">
          {distances.map(({ label, value }) => (
            <div key={label}>
              <dt>{label}</dt>
              <dd>{value}</dd>
            </div>
          ))}
        </dl>
      )}
      {children && <div className="sign-actions">{children}</div>}
    </section>
  );
}

const SHAPE = { gap: 0, head: 21, wing: 17 };

/** The arrow of a road sign. It points the way the piece goes on the board. */
export function Direction({ uci, orientation }: { uci: string; orientation: Side }) {
  return (
    <svg className="sign-direction" viewBox="0 0 64 64" aria-hidden>
      <path d={glyphPath(uci, orientation).shaft} />
      <path d={glyphPath(uci, orientation).head} />
    </svg>
  );
}

function glyphPath(uci: string, orientation: Side): ArrowPath {
  const from = cellOf(origin(uci), orientation);
  const to = cellOf(target(uci), orientation);
  const across = to.x - from.x;
  const along = to.y - from.y;
  // Long and short moves look the same on the sign, only the direction counts.
  const scale = 50 / Math.max(Math.abs(across), Math.abs(along));
  const half = { x: (across * scale) / 2, y: (along * scale) / 2 };
  return arrowPath(
    { x: 32 - half.x, y: 32 - half.y },
    { x: 32 + half.x, y: 32 + half.y },
    SHAPE,
  );
}
