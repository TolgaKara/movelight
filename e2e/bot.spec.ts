import { expect, open, sign, test } from "./test.ts";

test("only an account with the title BOT may connect", async ({ page }) => {
  await open(page, "Lichess bot");
  await page.getByLabel("Access token").fill("lip_person");
  await page.getByRole("button", { name: "Connect the bot" }).click();
  await expect(page.getByRole("alert")).toContainText("Me is not a bot account.");
  await expect(page.getByRole("button", { name: "Start the bot" })).toHaveCount(0);
});

test("the bot plays a game and stops after it", async ({ page, sites }) => {
  await open(page, "Lichess bot");
  await page.getByLabel("Access token").fill("lip_bot");
  await page.getByRole("button", { name: "Connect the bot" }).click();
  await page.getByRole("button", { name: "Start the bot" }).click();
  await expect(page.getByText("Connected to Lichess.")).toBeVisible();

  // People are not welcome unless the player allows it.
  sites.send({
    type: "challenge",
    challenge: {
      id: "person1",
      status: "created",
      challenger: { id: "human", name: "Human", title: null },
      variant: { key: "standard" },
      rated: false,
      speed: "blitz",
      timeControl: { type: "clock", limit: 300, increment: 0 },
    },
  });
  await expect(page.getByText("Declined the challenge of Human.")).toBeVisible();

  await page.getByRole("button", { name: "rival-bot" }).click();
  await expect(sign(page, /Your bot thinks|Waiting/)).toBeVisible();
  await page.getByRole("button", { name: "Stop after this game" }).click();
  await expect(page.getByText("The bot stops after this game.")).toBeVisible();
  await expect(page.getByText("Won against rival-bot.")).toBeVisible();
  await expect(page.getByRole("button", { name: "Start the bot" })).toBeVisible();
  expect(sites.calls.slice(0, 2)).toEqual(["decline person1", "create rival-bot"]);
  expect(sites.calls.filter((call) => call.startsWith("move"))).toHaveLength(4);

  await page.getByRole("button", { name: "Forget this account" }).click();
  await expect(page.getByLabel("Access token")).toBeVisible();
});
