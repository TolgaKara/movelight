import type { Page } from "@playwright/test";
import { Chess } from "chess.js";

import type { Puzzle } from "../src/lib/types.ts";
import {
  distance,
  expect,
  followArrow,
  move,
  open,
  sign,
  test,
  waitForMove,
} from "./test.ts";

/** Runs the action and returns the puzzle that it brings to the screen. */
async function puzzleAfter(page: Page, action: () => Promise<void>): Promise<Puzzle> {
  const response = page.waitForResponse("**/invoke/next_puzzle");
  await action();
  return (await (await response).json()) as Puzzle;
}

async function solve(page: Page, { moves }: Puzzle): Promise<void> {
  for (let index = 1; index < moves.length; index += 2) {
    await waitForMove(page, moves[index - 1] ?? "");
    await move(page, moves[index] ?? "");
  }
}

test("solving a puzzle raises the rating", async ({ page }) => {
  const puzzle = await puzzleAfter(page, () => open(page, "Tactics"));
  expect(Math.abs(puzzle.rating - 1000)).toBeLessThan(200);
  await solve(page, puzzle);
  await expect(sign(page, "Solved")).toBeVisible();
  await expect(distance(page, "Your rating")).toHaveText(/^1\d\d\d \(\+\d+\)$/);

  const next = await puzzleAfter(page, () => page.keyboard.press("Enter"));
  expect(next.name).not.toBe(puzzle.name);
  await open(page, "Today");
  await expect(page.getByRole("button", { name: "New tactics" })).toHaveText(/9$/);
});

test("a wrong move counts, but the puzzle can still be solved", async ({ page }) => {
  const puzzle = await puzzleAfter(page, () => open(page, "Tactics"));
  const [first = "", solution = ""] = puzzle.moves;
  await waitForMove(page, first);
  const chess = new Chess(puzzle.startFen);
  chess.move(first);
  const wrong = chess
    .moves({ verbose: true })
    .find((one) => one.lan !== solution && !one.promotion && !one.san.endsWith("#"));
  await move(page, wrong?.lan ?? "");
  await expect(page.getByText("There is something better.")).toBeVisible();
  await expect(sign(page, "to move")).toBeVisible();
  await solve(page, puzzle);
  await expect(sign(page, "Solved with help")).toBeVisible();
  await expect(distance(page, "Your rating")).toHaveText(/\(−\d+\)$/);
});

test("mate puzzles count the moves to checkmate", async ({ page }) => {
  await open(page, "Checkmates");
  const puzzle = await puzzleAfter(page, () =>
    page.getByRole("button", { name: /Smothered mate/ }).click(),
  );
  const count = puzzle.moves.length / 2;
  await expect(distance(page, "Checkmate")).toHaveText(
    count === 1 ? "1 move" : `${count} moves`,
  );
  await solve(page, puzzle);
  await expect(page.locator(".sign-text")).toContainText("Smothered mate");
});

test("following the signs leads two rooks to checkmate", async ({ page }) => {
  await open(page, "Checkmates");
  await page.getByRole("button", { name: /Two rooks/ }).click();
  const help = page.locator("button:enabled", { hasText: "Show the move" });
  const mate = sign(page, /^Checkmate/);
  const counts: number[] = [];
  while (!(await mate.isVisible())) {
    await help.click();
    await expect(distance(page, "Checkmate")).toHaveText(/^\d+ moves?$/);
    counts.push(parseInt(await distance(page, "Checkmate").innerText()));
    await followArrow(page);
    await expect(mate.or(help)).toBeVisible();
  }
  expect(counts.at(-1)).toBe(1);
  expect(counts.length).toBeLessThan(15);
  await page.getByRole("button", { name: "All checkmates" }).click();
  await expect(page.getByRole("button", { name: /Two rooks/ })).toContainText(
    `${counts.length} moves`,
  );
});

test("an opening is learned with arrows and repeated from memory", async ({ page }) => {
  await open(page, "Openings");
  await page.getByRole("searchbox").fill("caro advance");
  await page
    .getByRole("button", { name: /Caro-Kann Defense: Advance/ })
    .first()
    .click();
  await expect(sign(page, "Caro-Kann Defense: Advance Variation")).toBeVisible();
  await page.getByRole("button", { name: "Practise" }).click();

  const line: string[] = [];
  const memory = sign(page, "Now from memory");
  const arrow = page.locator('.arrow[data-tone="best"]');
  while (!(await memory.isVisible())) {
    const uci = await followArrow(page);
    line.push(uci);
    await waitForMove(page, uci);
    await expect(
      memory.or(arrow.and(page.locator(`:not([data-uci="${uci}"])`))),
    ).toBeVisible();
  }
  expect(line.length).toBeGreaterThan(3);
  await page.keyboard.press("Enter");
  for (const uci of line) {
    await expect(sign(page, "Your move").or(sign(page, "No mistake"))).toBeVisible();
    await expect(arrow).toHaveCount(0);
    await move(page, uci);
    await waitForMove(page, uci);
  }
  await expect(sign(page, "No mistake")).toBeVisible();
});

test("master games can be replayed", async ({ page }) => {
  await open(page, "Openings");
  await expect(sign(page, "Openings")).toBeVisible();
  await page
    .locator("section", { hasText: "Games to learn from" })
    .getByRole("button")
    .first()
    .click();
  const close = page.getByRole("button", { name: "Close the game" });
  await expect(close).toBeVisible();
  await page.keyboard.press("ArrowDown");
  await expect(page.locator(".scoresheet-move").last()).toHaveAttribute(
    "aria-current",
    "step",
  );
  await close.click();
  await expect(close).toBeHidden();
});
