import { describe, expect, test } from "vitest";

import { SOUNDS, strike } from "./sound.ts";

const RATE = 48_000;

describe.each(Object.entries(SOUNDS))("the sound %s", (_, strikes) => {
  const samples = strike(strikes, RATE);
  const loudness = (part: Float32Array) =>
    20 *
    Math.log10(Math.sqrt(part.reduce((sum, one) => sum + one * one, 0) / part.length));

  test("is loud enough for the speakers of a laptop", () => {
    expect(loudness(samples.subarray(0, RATE * 0.1))).toBeGreaterThan(-20);
  });

  test("is never distorted", () => {
    expect(samples.every((value) => Math.abs(value) < 0.9)).toBe(true);
  });

  test("starts and ends without a crackle", () => {
    expect(Math.abs(samples[0] ?? 1)).toBeLessThan(0.01);
    expect(Math.abs(samples.at(-1) ?? 1)).toBeLessThan(0.01);
  });

  test("is over quickly", () => {
    expect(samples.length / RATE).toBeLessThan(0.7);
  });
});
