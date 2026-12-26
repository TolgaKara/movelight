import "./rating-chart.css";

import { type PointerEvent, useMemo, useState } from "react";

import type { DayRating } from "../lib/types.ts";

const DATE = new Intl.DateTimeFormat("en", { day: "numeric", month: "short" });

/** The rating at the end of each day of practice. One day alone is not a course yet. */
export function RatingChart({ history }: { history: readonly DayRating[] }) {
  return history.length < 2 ? null : <Chart history={history} />;
}

function Chart({ history }: { history: readonly DayRating[] }) {
  const [hovered, setHovered] = useState<number | null>(null);
  const { points, ticks } = useMemo(() => layout(history), [history]);
  const last = points.at(-1);
  if (!last) return null;
  const shown = hovered === null ? null : points[hovered];

  function nearest(event: PointerEvent<HTMLElement>): number {
    const box = event.currentTarget.getBoundingClientRect();
    const x = ((event.clientX - box.left) / box.width) * 100;
    let best = 0;
    points.forEach((point, index) => {
      if (Math.abs(point.x - x) < Math.abs((points[best]?.x ?? 0) - x)) best = index;
    });
    return best;
  }

  return (
    <figure className="rating-chart">
      <div
        className="rating-chart-plot"
        onPointerMove={(event) => {
          setHovered(nearest(event));
        }}
        onPointerLeave={() => {
          setHovered(null);
        }}
      >
        {ticks.map(({ value, y }) => (
          <span key={value} className="rating-chart-tick" style={{ top: `${y}%` }}>
            <span className="number">{value}</span>
          </span>
        ))}
        <svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden>
          <path d={`M${points.map(({ x, y }) => `${x} ${y}`).join("L")}`} />
        </svg>
        {shown && (
          <span className="rating-chart-line" style={{ left: `${shown.x}%` }} />
        )}
        <span
          className="rating-chart-dot"
          style={{ left: `${(shown ?? last).x}%`, top: `${(shown ?? last).y}%` }}
        />
        {shown && (
          <span
            className="rating-chart-text"
            data-side={shown.x > 60 ? "left" : "right"}
            style={{ left: `${shown.x}%` }}
          >
            <strong>{shown.rating}</strong> {shown.date}
          </span>
        )}
      </div>
      <figcaption className="soft">
        <span>{points[0]?.date}</span>
        <span>{last.date}</span>
      </figcaption>
      <table className="reader-only">
        <caption>Rating by day</caption>
        <tbody>
          {points.map(({ date, rating }) => (
            <tr key={date}>
              <th>{date}</th>
              <td>{rating}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </figure>
  );
}

/** Places days and ratings in percent of the drawing area. */
export function layout(history: readonly DayRating[]) {
  // Without a rating there is no scale, and the loop below would never end.
  if (history.length === 0) return { points: [], ticks: [] };
  const times = history.map(({ day }) => Date.parse(`${day}T12:00:00`));
  const ratings = history.map(({ rating }) => rating);
  const start = times[0] ?? 0;
  const span = (times.at(-1) ?? 0) - start || 1;
  const lowest = Math.min(...ratings);
  const highest = Math.max(...ratings);
  const step = niceStep(highest - lowest);
  const bottom = Math.floor(lowest / step) * step;
  const top = Math.max(bottom + step, Math.ceil(highest / step) * step);
  const y = (value: number) => 100 - ((value - bottom) / (top - bottom)) * 100;
  const ticks = [];
  for (let value = bottom; value <= top; value += step)
    ticks.push({ value, y: y(value) });
  const points = history.map(({ rating }, index) => ({
    rating,
    date: DATE.format(times[index]),
    x: (((times[index] ?? 0) - start) / span) * 100,
    y: y(rating),
  }));
  return { points, ticks };
}

function niceStep(range: number): number {
  return [25, 50, 100, 200, 500].find((step) => range / step <= 3) ?? 1000;
}
