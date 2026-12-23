// Shows what this window of the list is sent, as it comes. It is lit for a moment, and its name goes on the list beside the
// page.
//
// Datastar tells the document of whatever it puts on the page, in an event of its own. What is written here is under `keep`
// in the template, so the server leaves it alone.

const LIT = { color: "var(--strong)" };
const GROUND = { backgroundColor: "color-mix(in srgb, var(--brand) 18%, var(--bg))" };
const MOST = 8;
const WHOLE = "the page";
/** The firm answers when it does, whatever was pressed meanwhile. */
const BY_ITSELF = ["quote", "the price"];

document.addEventListener("datastar-fetch", ({ detail: { type, el, argsRaw } }) => {
  if (type === "started" && el.method === "post") said = undefined;
  if (type !== "datastar-patch-elements") return;
  const sent = names(argsRaw);

  // By the next frame, Datastar has put it on the page.
  requestAnimationFrame(() => {
    for (const name of sent) {
      const element = document.getElementById(name);
      if (name === "queries") showAsked();
      // The minutes since the firm answered are sent as they pass, and nobody did anything.
      else if (element instanceof HTMLTimeElement) continue;
      else {
        if (name === WHOLE) count = asked();
        light(element);
        show(name);
      }
    }
  });
});

/** The `id` of each element that was sent, or of the one that was taken away. */
function names({ elements = "", selector = "", mode }) {
  if (mode === "remove") {
    const [, id] = selector.split('"');
    return [`no ${id}`];
  }
  if (elements.startsWith("<!")) return [WHOLE];

  const sent = document.createElement("template");
  sent.innerHTML = elements;
  return Array.from(sent.content.children, (element) => element.id);
}

function show(name) {
  const line = document.createElement("li");
  line.textContent = name;
  const lines = document.getElementById("sent");
  lines.prepend(line);
  lines.children[MOST]?.remove();
  light(line);
  tell({ sent: [name] });
}

/** How much the database was asked, as the page has it. */
function asked() {
  return document.querySelector("#queries ol").start;
}

let count = asked();

/** What the database was asked follows every press, and only the lines that are new are lit. */
function showAsked() {
  const lines = document.querySelectorAll("#queries li");
  const fresh = Array.from(lines).slice(0, Math.max(0, asked() - count));
  count = asked();
  fresh.forEach(light);
  // A window asks for all that it shows each minute, as it connects again, and is sent nothing for it.
  tell({ asked: fresh.map((line) => line.textContent) });
}

function light(element) {
  if (!element) return;
  fade(element, { ...LIT, ...GROUND });
  // What has a colour of its own, as a step that is done has, is too faint for this ground.
  for (const within of element.querySelectorAll("*")) fade(within, LIT);
}

function fade(element, from) {
  element.animate([from, { ...from, offset: 0.7 }, {}], 2000);
}

let said;
let over;

/** What comes of one press comes in several pieces, at most a quarter of a second after one another, and is said together. */
function tell({ asked = [], sent = [] }) {
  const isOfPress = (name) => !BY_ITSELF.includes(name);
  said ??= { asked: new Set(), sent: new Set() };
  asked.filter(isOfPress).forEach((name) => said.asked.add(name));
  sent.filter(isOfPress).forEach((name) => said.sent.add(name));
  clearTimeout(over);
  over = setTimeout(() => (said = undefined), 700);

  const line = document.getElementById("told");
  if (said.sent.size) {
    line.textContent = `Queries: ${list(said.asked)}. Sent: ${list(said.sent)}.`;
    light(line);
  }
}

const list = (names) => [...names].join(", ") || "nothing";
