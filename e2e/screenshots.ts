// Takes the pictures for the README: pnpm screenshots

import { join } from "node:path";

import { type Page, webkit } from "@playwright/test";

import { startBridge } from "./bridge.ts";
import { PLAYER, startSites } from "./sites.ts";

const FOLDER = join(import.meta.dirname, "../docs");
/** Légal's trap: Black took the queen, and White mates in two. */
const LEGAL = "e2e4 e7e5 g1f3 d7d6 f1c4 c8g4 b1c3 g7g6 f3e5 g4d1";

const click = (page: Page, name: string | RegExp) =>
  page.getByRole("button", { name }).first().click();

const pictures: Record<string, (page: Page) => Promise<void>> = {
  play: async (page) => {
    await click(page, "Openings");
    for (const uci of LEGAL.split(" ")) {
      for (const square of [uci.slice(0, 2), uci.slice(2)]) {
        const box = await page.locator(`[data-square="${square}"]`).boundingBox();
        if (box) await page.mouse.click(box.x + 20, box.y + 20);
      }
    }
    await click(page, "Play it");
    await page.getByText("White", { exact: true }).click();
    await click(page, "Start game");
    await page.waitForTimeout(4000);
  },
  checkmates: async (page) => {
    await click(page, "Checkmates");
    await page.getByText("Bishop and knight").waitFor();
  },
  openings: async (page) => {
    await click(page, "Openings");
    await page.getByRole("searchbox").fill("italian");
    await click(page, /Italian Game/);
    await page.getByText("Games to learn from").waitFor();
  },
  review: async (page) => {
    await click(page, "My games");
    await page.getByLabel("Your user name").fill(PLAYER);
    await click(page, "Import games");
    await click(page, /^pawnstorm_9/);
    await click(page, "To my first mistake");
    await click(page, "Next mistake");
  },
};

const sites = await startSites();
const browser = await webkit.launch();
await Promise.all(
  Object.entries(pictures).map(async ([name, steps]) => {
    const bridge = await startBridge({ MOVELIGHT_SITES: sites.address });
    const page = await browser.newPage({
      viewport: { width: 1280, height: 790 },
      deviceScaleFactor: 2,
    });
    await page.goto(bridge.address);
    await click(page, "I play now and then");
    await steps(page);
    await page.mouse.move(0, 0);
    await page.waitForTimeout(400);
    await page.screenshot({ path: join(FOLDER, `${name}.png`) });
    bridge.stop();
  }),
);
await browser.close();
sites.stop();
