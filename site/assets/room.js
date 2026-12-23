// The display on the first page says what the two windows beside it are sent. As something is pressed in one, a light runs
// along the cord from there to the display, and on to the other once the page is told.

const still = matchMedia("(prefers-reduced-motion: reduce)");
let pressed;
let hasBegun = false;
let said = { asked: new Set(), sent: new Set() };

addEventListener("message", ({ origin, source, data }) => {
  const from = [...document.querySelectorAll(".things iframe")].find((frame) => frame.contentWindow === source);
  if (origin !== location.origin || !from) return;

  // What the other window is sent comes of the same press.
  const goesOn = !data.isPress && (!data.isFirst || (pressed && from.id !== pressed));
  if (!goesOn) said = { asked: new Set(), sent: new Set() };
  if (data.isPress) {
    pressed = from.id;
    hasBegun = true;
    run(pressed, "0%", "100%");
  }
  data.asked.forEach((name) => said.asked.add(name));
  data.sent.forEach((name) => said.sent.add(name));
  // The price comes by itself, and the display says what to do until somebody does something.
  if (!hasBegun && [...said.sent].every((name) => name === "quote")) return;

  show();
  if (!pressed || from.id === pressed || !data.sent.length) return;
  // It has come to the other, whoever pressed.
  run(from.id, "100%", "0%");
  pressed = undefined;
});

/** Both windows ask and are sent the same, which is said once. */
function show() {
  if (!said.sent.size) return;
  const lines = [["Queries", said.asked], ["Sent", said.sent]].map(([what, names]) => {
    const line = document.createElement("span");
    const says = document.createElement("b");
    says.textContent = [...names].join(", ") || "nothing";
    line.append(`${what} `, says);
    return line;
  });
  document.getElementById("told").replaceChildren(...lines);
}

/** Along the cord of one of them, which begins at its window and ends at the display. */
function run(name, from, to) {
  if (still.matches) return;
  const light = document.querySelector(`.things i.${name}`);
  light?.animate({ offsetDistance: [from, to], opacity: [1, 1] }, { duration: 260, easing: "ease-in-out" });
}
