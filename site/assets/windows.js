// The line over the two windows of the first page says what they are sent. Both are told of the same press, which is said once.

let pressed;
let hasBegun = false;
let said = { asked: new Set(), sent: new Set() };

addEventListener("message", ({ origin, source, data }) => {
  const from = [...document.querySelectorAll(".windows iframe")].find((frame) => frame.contentWindow === source);
  if (origin !== location.origin || !from) return;

  // What the other window is sent comes of the same press.
  const goesOn = !data.isPress && (!data.isFirst || (pressed && from.id !== pressed));
  if (!goesOn) said = { asked: new Set(), sent: new Set() };
  if (data.isPress) {
    pressed = from.id;
    hasBegun = true;
  }
  data.asked.forEach((name) => said.asked.add(name));
  data.sent.forEach((name) => said.sent.add(name));
  // The price comes by itself, and the line says what to do until somebody does something.
  if (!hasBegun && [...said.sent].every((name) => name === "quote")) return;

  show();
  if (from.id !== pressed && data.sent.length) pressed = undefined;
});

function show() {
  if (!said.sent.size) return;
  const list = (names) => [...names].join(", ") || "nothing";
  document.getElementById("told").textContent = `Queries: ${list(said.asked)}. Sent to each: ${list(said.sent)}.`;
}
