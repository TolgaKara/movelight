import { expect, followArrow, move, open, sign, test, waitForMove } from "./test.ts";

test("the green arrow shows a move, and the opponent answers it", async ({ page }) => {
  await open(page, "Play");
  await page.getByRole("button", { name: "Start game" }).click();
  await expect(page.locator(".sign-distances")).toContainText("not in sight");
  await followArrow(page);

  const moves = page.getByRole("list", { name: "Moves" }).getByRole("button");
  await expect(moves).toHaveCount(2);
  await expect(moves.first().getByRole("img")).toBeVisible();

  await followArrow(page);
  await expect(moves).toHaveCount(4);
  await page.getByRole("button", { name: "Take back" }).click();
  await expect(moves).toHaveCount(2);
});

test("help comes only when it is wanted", async ({ page }) => {
  await open(page, "Play");
  await page.getByText("On request").click();
  await page.getByRole("button", { name: "Start game" }).click();
  await expect(sign(page, "Your move")).toBeVisible();
  await expect(page.locator(".arrow")).toHaveCount(0);
  await page.keyboard.press("h");
  await expect(page.locator(".arrow")).toHaveCount(1);

  await page.getByText("Never").click();
  await expect(page.locator(".arrow")).toHaveCount(0);
  await expect(page.locator(".eval-bar")).toHaveCount(0);
});

test("a piece can be dragged and moved with the keyboard", async ({ page }) => {
  await open(page, "Play");
  await page.getByRole("button", { name: "Start game" }).click();
  const from = await page.locator('[data-square="e2"]').boundingBox();
  const to = await page.locator('[data-square="e4"]').boundingBox();
  if (!from || !to) throw new Error("The board is missing.");
  await page.mouse.move(from.x + 30, from.y + 30);
  await page.mouse.down();
  await page.mouse.move(to.x + 30, to.y + 30, { steps: 5 });
  await page.mouse.up();
  const moves = page.getByRole("list", { name: "Moves" }).getByRole("button");
  await expect(moves).toHaveCount(2);

  await page.locator('[data-square="d2"]').focus();
  await page.keyboard.press("Enter");
  await page.keyboard.press("ArrowUp");
  await page.keyboard.press("Enter");
  await expect(moves).toHaveCount(4);
  await expect(moves.nth(2)).toHaveText(/^d3/);
});

test("a game survives a look at another section and can be given up", async ({
  page,
}) => {
  await open(page, "Play");
  await page.getByText("Black", { exact: true }).click();
  await page.getByRole("button", { name: "Start game" }).click();
  const moves = page.getByRole("list", { name: "Moves" }).getByRole("button");
  await expect(moves).toHaveCount(1);
  await open(page, "Settings");
  await open(page, "Play");
  await expect(moves).toHaveCount(1);
  await page.getByRole("button", { name: "Resign" }).click();
  await expect(sign(page, "You resigned")).toBeVisible();
  await move(page, "e7e5");
  await expect(moves).toHaveCount(1);
});

test("two friends share the board, and the signs help both", async ({ page }) => {
  await open(page, "Play");
  await page.getByText("A friend").click();
  await expect(page.getByText("Show both of you the way")).toBeVisible();
  await page.getByRole("button", { name: "Start game" }).click();
  await expect(page.locator(".sign-distances")).toContainText("Chances for White");
  const white = await followArrow(page);
  await waitForMove(page, white);
  await expect(page.locator(".sign-distances")).toContainText("Chances for Black");
  const black = await followArrow(page);
  await waitForMove(page, black);
  await page.getByRole("button", { name: "Take back" }).click();
  await waitForMove(page, white);

  const corner = page.locator("[data-square]").first();
  await expect(corner).toHaveAttribute("data-square", "a8");
  await page.getByRole("button", { name: "Turn the board" }).click();
  await expect(corner).toHaveAttribute("data-square", "h1");

  await page.getByText("Never").click();
  await expect(sign(page, "Black to move")).toBeVisible();
  await page.getByRole("button", { name: "Resign" }).click();
  await expect(sign(page, "Black resigned")).toBeVisible();
});
