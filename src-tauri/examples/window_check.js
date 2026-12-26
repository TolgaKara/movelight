// Follows the arrows to checkmate. Runs inside the window, see window_check.rs.

(async () => {
  const until = async (find) => {
    for (;;) {
      const found = find();
      if (found) return found;
      await new Promise((resolve) => setTimeout(resolve, 30));
    }
  };
  const button = (text) =>
    [...document.querySelectorAll("button:enabled")].find((one) =>
      one.textContent.startsWith(text),
    );
  const click = async (text) => (await until(() => button(text))).click();

  await click("I play now and then");
  await click("Checkmates");
  await click("Two rooks");
  for (;;) {
    await click("Show the move");
    const arrow = await until(() => document.querySelector(".arrow"));
    const [from, to] = arrow.dataset.uci
      .match(/../g)
      .map((square) => document.querySelector(`[data-square="${square}"]`));
    from.click();
    await until(() => from.getAttribute("aria-pressed") === "true");
    to.click();
    await until(() => !document.querySelector(".arrow"));
  }
})();
