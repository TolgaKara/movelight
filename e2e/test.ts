// The interface together with the real backend, engine and training data. Only Lichess and
// Chess.com are replaced.

import { expect, type Page, test as base } from "@playwright/test";

import { startBridge } from "./bridge.ts";
import { type Sites, startSites } from "./sites.ts";

export { expect };

export const test = base.extend<{ sites: Sites }>({
  // eslint-disable-next-line no-empty-pattern -- Playwright reads the names from here.
  sites: async ({}, provide) => {
    const sites = await startSites();
    await provide(sites);
    sites.stop();
  },
  /** Opens the application for a player with a rating of 1000. */
  page: async ({ page, sites }, provide) => {
    const bridge = await startBridge({ MOVELIGHT_SITES: sites.address });
    const errors: string[] = [];
    page.on("pageerror", (error) => errors.push(error.message));
    page.on("console", (message) => {
      if (message.text().includes("Content Security Policy"))
        errors.push(message.text());
    });
    await page.goto(bridge.address);
    await page.getByRole("button", { name: "I play now and then" }).click();
    await provide(page);
    bridge.stop();
    expect(errors).toEqual([]);
  },
});

export async function open(page: Page, section: string): Promise<void> {
  const navigation = page.getByRole("navigation");
  await navigation.getByRole("button", { name: section }).click();
}

/** The title of the sign, which tells the player what to do. */
export function sign(page: Page, title: string | RegExp) {
  return page.locator(".sign-title", { hasText: title });
}

/** The value of a line like "Checkmate – 4 moves". */
export function distance(page: Page, label: string) {
  return page.locator(".sign-distances > div", { hasText: label }).locator("dd");
}

/** Moves a piece the way most people do, with two clicks. */
export async function move(page: Page, uci: string): Promise<void> {
  await clickSquare(page, uci.slice(0, 2));
  await clickSquare(page, uci.slice(2, 4));
  if (uci.length > 4) {
    await page
      .getByRole("group", { name: "Promote to" })
      .getByRole("button")
      .first()
      .click();
  }
}

async function clickSquare(page: Page, square: string): Promise<void> {
  const box = await page.locator(`[data-square="${square}"]`).boundingBox();
  if (!box) throw new Error(`${square} is not on the screen.`);
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
}

/** Waits for the green arrow and plays its move. */
export async function followArrow(page: Page): Promise<string> {
  const arrow = page.locator('.arrow[data-tone="best"]');
  await expect(arrow).toBeVisible();
  const uci = (await arrow.getAttribute("data-uci")) ?? "";
  await move(page, uci);
  return uci;
}

/**
 * Waits until this move is the last one on the board. Where it starts tells it apart from
 * the move before, which ends on the same square if this one takes back.
 */
export async function waitForMove(page: Page, uci: string): Promise<void> {
  const start = page.locator(`[data-square="${uci.slice(0, 2)}"]`);
  await expect(start).toHaveAttribute("data-played", "true");
}
