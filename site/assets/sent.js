// Shows what this window of the list is sent, as it comes. It is red for a moment, and its name goes on the list beside the
// page. A page that has this window in a frame is told as well.
//
// Datastar tells the document of whatever it puts on the page, in an event of its own. What is written here is under `keep`
// in the template, so the server leaves it alone.

const RED = { color: "var(--red)", "--done": "var(--red)" };
const MOST = 8;
const WHOLE = "the page";

document.addEventListener("datastar-fetch", ({ detail: { type, el, argsRaw } }) => {
  if (type === "started" && el.method === "post") tell({ isPress: true });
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
        redden(element);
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
  redden(line);
  tell({ sent: [name] });
}

/** How much the database was asked, as the page has it. */
function asked() {
  return document.querySelector("#queries ol").start;
}

let count = asked();

/** What the database was asked follows every press, and only the lines that are new are red. */
function showAsked() {
  const lines = document.querySelectorAll("#queries li");
  const fresh = Array.from(lines).slice(0, Math.max(0, asked() - count));
  count = asked();
  fresh.forEach(redden);
  // A window asks for all that it shows each minute, as it connects again, and is sent nothing for it.
  tell({ asked: fresh.map((line) => line.textContent) });
}

function redden(element) {
  element?.animate([RED, { ...RED, offset: 0.8 }, {}], 2500);
}

let said;
let over;

/** What comes of one press comes in several pieces, at most a quarter of a second after one another, and is said together. */
function tell({ isPress = false, asked = [], sent = [] }) {
  const isFirst = isPress || !said;
  if (isFirst) said = { asked: new Set(), sent: new Set() };
  asked.forEach((name) => said.asked.add(name));
  sent.forEach((name) => said.sent.add(name));
  clearTimeout(over);
  over = setTimeout(() => (said = undefined), 700);

  if (parent !== window) parent.postMessage({ isPress, isFirst, asked, sent }, location.origin);
  const line = document.getElementById("told");
  if (line && said.sent.size) {
    line.textContent = `Queries: ${list(said.asked)}. Sent: ${list(said.sent)}.`;
    redden(line);
  }
}

const list = (names) => [...names].join(", ") || "nothing";
