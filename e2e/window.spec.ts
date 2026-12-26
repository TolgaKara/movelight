import { expect, open, test } from "./test.ts";

const SECTIONS = [
  "Today",
  "Play",
  "Openings",
  "Tactics",
  "Checkmates",
  "My games",
  "Settings",
];

test("settings are remembered", async ({ page }) => {
  await open(page, "Settings");
  await page.getByText("Night").click();
  await page.getByText("Sounds").click();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  await page.reload();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  await open(page, "Settings");
  await expect(page.getByRole("switch", { name: "Sounds" })).not.toBeChecked();
});

test("every section fits into the smallest window", async ({ page }) => {
  await page.setViewportSize({ width: 940, height: 640 });
  for (const section of [...SECTIONS, "Set up a bot"]) {
    if (section === "Set up a bot")
      await page.getByRole("button", { name: section }).click();
    else await open(page, section);
    await expect(page.locator("main")).not.toBeEmpty();
    const { wide, high } = await page.evaluate(() => ({
      wide: document.documentElement.scrollWidth - window.innerWidth,
      high: document.documentElement.scrollHeight - window.innerHeight,
    }));
    expect({ section, wide, high }).toEqual({ section, wide: 0, high: 0 });
    for (const button of await page.locator("main button:not(.board *)").all()) {
      await button.scrollIntoViewIfNeeded();
      await expect(button).toBeInViewport();
    }
  }
});
