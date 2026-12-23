// The display on the first page says what the two windows beside it are sent. As something is pressed in one, a light runs
// along the cord from there to the display, and on to the other once the page is told.

const still = matchMedia("(prefers-reduced-motion: reduce)");
const once = (names) => [...new Set(names)].join(", ");
let pressed;
let hasBegun = false;

addEventListener("message", ({ origin, source, data }) => {
  const from = [...document.querySelectorAll(".things iframe")].find((frame) => frame.contentWindow === source);
  if (origin !== location.origin || !from) return;

  if (data.pressed) {
    pressed = from.id;
    hasBegun = true;
    run(pressed, "0%", "100%");
  }
  // The price comes by itself, and the display says what to do until somebody does something.
  if (data.sent.every((name) => name === "quote" && !hasBegun)) return;
  show(data);
  if (from.id === pressed) return;
  // It has come to the other, whoever pressed.
  if (pressed) run(from.id, "100%", "0%");
  pressed = undefined;
});

function show({ asked, sent }) {
  const lines = [["Asked", asked], ["Sent", sent]].map(([what, names]) => {
    const line = document.createElement("span");
    const says = document.createElement("b");
    says.textContent = once(names);
    line.append(`${what} `, says);
    return line;
  });
  document.getElementById("told")?.replaceChildren(...lines);
}

/** Along the cord of one of them, which begins at its window and ends at the display. */
function run(name, from, to) {
  if (still.matches) return;
  const light = document.querySelector(`.things i.${name}`);
  light?.animate({ offsetDistance: [from, to], opacity: [1, 1] }, { duration: 260, easing: "ease-in-out" });
}
