// Shows what this window is sent as it comes. It is printed in red, the ticket that it is on sways, and its name goes on
// the list beside the kitchen, or on a slip over the rail if that is out of sight. A ticket also stirs as the pointer goes
// past it. Nothing moves otherwise.
//
// Datastar tells the document of whatever it puts on the page, in an event of its own. The list is under `keep` in the
// template, so the server leaves it alone and this can write to it.

const NEW = "var(--new)";
const MOST = 8;
const WHOLE = "the page";
const HANGING = ".rail > *, header.hang nav a, .stations a";
const still = matchMedia("(prefers-reduced-motion: reduce)");

document.addEventListener("datastar-fetch", ({ detail }) => {
  if (detail.type !== "datastar-patch-elements") return;
  const sent = names(detail.argsRaw);

  // By the next frame, Datastar has put it on the page.
  requestAnimationFrame(() => {
    for (const name of sent) {
      if (name === "queries") {
        printAsked();
        continue;
      }
      if (name === WHOLE) count = asked();

      const element = document.getElementById(name);
      // How long a ticket has waited is sent each minute, and would soon be all that is on the list.
      if (!(element instanceof HTMLTimeElement)) list(name);
      print(element);
      sway(element?.closest(HANGING), 11);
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

function list(name) {
  const lines = document.getElementById("sent");
  if (!lines) return;

  const line = document.createElement("li");
  line.textContent = name;
  lines.prepend(line);
  lines.children[MOST]?.remove();
  feed(lines);
  print(line);
  slip("Sent", [line]);
}

/** How much the database was asked, as the page has it. */
function asked() {
  return document.querySelector("#queries ol")?.start ?? 0;
}

let count = asked();

/** What the database was asked follows every press, and only the lines that are new are printed. */
function printAsked() {
  const lines = document.querySelector("#queries ol");
  if (!lines) return;

  feed(lines);
  const fresh = Array.from(lines.children).slice(0, Math.max(0, asked() - count));
  fresh.forEach(print);
  slip("Asked", fresh);
  count = asked();
}

const LASTS = 6000;
let paper;
let waiting;

/** The same lines where whoever pressed can see them, if they are not in sight. It leads to all of them. */
async function slip(what, lines) {
  const says = lines.map((line) => `${what} ${line.textContent}`);
  if (!says.length || (await isInSight(lines[0]))) return;

  if (!paper?.isConnected) {
    paper = document.createElement("a");
    paper.className = "slip";
    paper.href = "#printout";
    document.querySelector("main .hang").append(paper);
  }
  for (const text of says) {
    const line = document.createElement("span");
    line.textContent = text;
    paper.append(line);
    print(line);
  }
  while (paper.children.length > 6) paper.firstChild.remove();

  clearTimeout(waiting);
  waiting = setTimeout(putAway, LASTS);
}

/** Not from under a finger, or from whoever has come to it with the keyboard. */
function putAway() {
  if (paper.matches(":hover, :focus")) waiting = setTimeout(putAway, LASTS);
  else paper.remove();
}

/** Whether all of an element can be seen, in the window and in whatever it scrolls in. */
function isInSight(element) {
  return new Promise((tell) => {
    const watch = new IntersectionObserver(([{ intersectionRatio }]) => {
      watch.disconnect();
      tell(intersectionRatio > 0.9);
    });
    watch.observe(element);
  });
}

/** From left to right in red, which is ink again a little later. It is masked and not clipped, since what is clipped
 *  cannot be pressed, and a hand may be there before the printer is. */
function print(element) {
  element?.animate([{ color: NEW }, { color: NEW, offset: 0.8 }, {}], 2500);
  if (still.matches) return;
  const mask = { maskImage: "linear-gradient(#000, #000)", maskRepeat: "no-repeat" };
  element?.animate(
    [{ ...mask, maskSize: "0 100%" }, { ...mask, maskSize: "100% 100%" }],
    { duration: 320, easing: "steps(9)" },
  );
}

/** The paper goes up by a line. */
function feed(lines) {
  if (still.matches) return;
  for (const line of lines?.children ?? []) {
    line.animate({ translate: ["0 100%", "0 0"] }, { duration: 160, easing: "steps(3)" });
  }
}

const swaying = new WeakMap();

/** A push of so many degrees, which comes to rest as a sheet of paper that hangs by its top does. */
function sway(element, push, aside = 0) {
  if (!element || still.matches) return;
  // One that still moves is not pushed again by less.
  const before = swaying.get(element);
  if (before?.playState === "running" && push * (1 - before.currentTime / 3000) < 6) return;

  const swing = Array.from({ length: 41 }, (_, step) => {
    const much = Math.exp(-step / 9) * Math.sin(step / 2.1);
    return { transform: `perspective(60rem) rotateX(${push * much}deg) rotateZ(${aside * much}deg)` };
  });
  swaying.set(element, element.animate(swing, 3000));
}

// The air that a hand moves on its way past.
document.addEventListener("pointerover", ({ target, relatedTarget, movementX, pointerType }) => {
  const element = target.closest?.(HANGING);
  if (pointerType !== "mouse" || !element || element.contains(relatedTarget)) return;
  const speed = Math.max(-12, Math.min(12, movementX));
  sway(element, 3 + Math.abs(speed) / 3, -speed / 6);
});
