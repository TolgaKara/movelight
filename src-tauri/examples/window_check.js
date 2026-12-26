// Follows the arrows to checkmate. Runs inside the window, see window_check.rs.

// Measures what would go to the speakers, and keeps them silent.
window.loudest = 0;
const connect = AudioNode.prototype.connect;
AudioNode.prototype.connect = function (target, ...rest) {
  if (!(target instanceof AudioDestinationNode)) {
    return connect.call(this, target, ...rest);
  }
  const meter = target.context.createScriptProcessor(1024, 1, 1);
  meter.onaudioprocess = ({ inputBuffer }) => {
    window.loudest = Math.max(window.loudest, ...inputBuffer.getChannelData(0));
  };
  connect.call(this, meter);
  return connect.call(meter, target);
};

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

  const followArrow = async () => {
    const arrow = await until(() => document.querySelector(".arrow"));
    const { uci } = arrow.dataset;
    const [from, to] = uci
      .match(/../g)
      .map((square) => document.querySelector(`[data-square="${square}"]`));
    from.click();
    await until(() => from.getAttribute("aria-pressed") === "true");
    to.click();
    await until(() => document.querySelector(".arrow")?.dataset.uci !== uci);
  };

  await click("I play now and then");

  // Two people who move without a break: every question replaces the one before.
  await click("Play");
  (await until(() => document.querySelector('input[name="level"]'))).click();
  await click("Start game");
  for (let move = 0; move < 12; move += 1) await followArrow();

  await click("Checkmates");
  await click("Two rooks");
  for (;;) {
    await click("Show the move");
    await followArrow();
  }
})();
