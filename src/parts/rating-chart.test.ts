import { describe, expect, it } from "vitest";

import { layout } from "./rating-chart.tsx";

describe("layout of the rating chart", () => {
  it("copes with a player who has not practised yet", () => {
    expect(layout([])).toEqual({ points: [], ticks: [] });
  });

  it("copes with a single day", () => {
    const { points, ticks } = layout([{ day: "2026-12-01", rating: 1000 }]);
    expect(points).toEqual([expect.objectContaining({ x: 0, rating: 1000 })]);
    expect(ticks.length).toBeGreaterThan(1);
  });

  it("spreads the days by time and the ratings between round numbers", () => {
    const { points, ticks } = layout([
      { day: "2026-12-01", rating: 1010 },
      { day: "2026-12-02", rating: 1040 },
      { day: "2026-12-05", rating: 1090 },
    ]);
    expect(points.map(({ x }) => Math.round(x))).toEqual([0, 25, 100]);
    expect(ticks.map(({ value }) => value)).toEqual([1000, 1050, 1100]);
    expect(points.map(({ y }) => Math.round(y))).toEqual([90, 60, 10]);
  });

  it("does not draw a flat history on the edge of a missing scale", () => {
    const { points, ticks } = layout([
      { day: "2026-12-01", rating: 1000 },
      { day: "2026-12-02", rating: 1000 },
    ]);
    expect(ticks.map(({ value }) => value)).toEqual([1000, 1025]);
    expect(points.every(({ y }) => y === 100)).toBe(true);
  });

  it("keeps the number of lines small for a wide range", () => {
    const { ticks } = layout([
      { day: "2026-12-01", rating: 600 },
      { day: "2026-12-31", rating: 2350 },
    ]);
    expect(ticks.length).toBeLessThanOrEqual(6);
  });
});
