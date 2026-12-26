import type { MistakeCard } from "../src/lib/types.ts";
import { PLAYER } from "./sites.ts";
import { expect, move, open, sign, test } from "./test.ts";

test("imported games are reviewed, and mistakes become exercises", async ({ page }) => {
  await open(page, "My games");
  await page.getByLabel("Your user name").fill(PLAYER);
  await page.getByRole("button", { name: "Import games" }).click();
  await expect(page.getByText("24 new games.")).toBeVisible();
  await page.getByRole("button", { name: "Import games" }).click();
  await expect(page.getByText("No new games.")).toBeVisible();

  await page
    .getByRole("button", { name: /^pawnstorm_9/ })
    .first()
    .click();
  await page.getByRole("button", { name: "To my first mistake" }).click();
  await expect(page.locator(".sign-text")).toContainText("Better was");
  await expect(page.locator('.arrow[data-tone="best"]')).toBeVisible();
  await page.keyboard.press("ArrowUp");
  await expect(sign(page, /against pawnstorm_9/)).toBeVisible();

  await open(page, "Today");
  const answer = page.waitForResponse("**/invoke/mistake");
  await page.getByRole("button", { name: "Mistakes from your games" }).click();
  const card = (await (await answer).json()) as MistakeCard;
  await expect(sign(page, `You played ${card.played.san}`)).toBeVisible();
  await move(page, card.played.uci);
  await expect(page.getByText("That is what you played")).toBeVisible();
  await expect(sign(page, "You played")).toBeVisible();
  await move(page, card.played.best);
  await expect(page.getByText("The best move.")).toBeVisible();
});

test("games from Chess.com can be filtered", async ({ page }) => {
  await open(page, "My games");
  await page.getByText("Chess.com", { exact: true }).click();
  await page.getByLabel("Your user name").fill(PLAYER);
  await page.getByRole("button", { name: "Import games" }).click();
  await expect(page.getByText("5 new games.")).toBeVisible();
  const rows = page.locator("tbody tr").filter({ has: page.getByRole("button") });
  await expect(rows).toHaveCount(5);
  await page.getByLabel("Colour").selectOption("White");
  await expect(rows).toHaveCount(3);
  await page.getByLabel("Speed").selectOption("Bullet");
  await expect(page.getByText("No game fits these filters.")).toBeVisible();
});

test("an unknown player gets a clear answer", async ({ page }) => {
  await open(page, "My games");
  await page.getByLabel("Your user name").fill("nobody");
  await page.getByRole("button", { name: "Import games" }).click();
  await expect(page.getByRole("status")).toContainText("nobody");
});
