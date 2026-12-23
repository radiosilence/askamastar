// Lists what this window is sent, beside the kitchen, and shows each thing in red as it comes.
//
// Datastar tells the document of whatever it puts on the page, in an event of its own. The list is under `keep` in the
// template, so the server leaves it alone and this can write to it. Nothing else on the site has a script: this is only
// here to show what goes on.

const RED = "#e8001c";
const MOST = 12;

document.addEventListener("datastar-fetch", ({ detail }) => {
  const list = document.getElementById("sent");
  if (!list || detail.type !== "datastar-patch-elements") return;

  for (const name of names(detail.argsRaw)) {
    // The list of what was asked follows every press, and says so itself.
    if (name === "queries") continue;

    const item = document.createElement("li");
    item.textContent = name;
    list.prepend(item);
    list.children[MOST]?.remove();

    // By the next frame, Datastar has put it on the page.
    requestAnimationFrame(() => {
      redden(item);
      redden(document.getElementById(name));
    });
  }
});

/** The `id` of each element that was sent, or of the one that was taken away. */
function names({ elements = "", selector = "", mode }) {
  if (mode === "remove") {
    const [, id] = selector.split('"');
    return [`no ${id}`];
  }
  if (elements.startsWith("<!")) return ["the page"];

  const sent = document.createElement("template");
  sent.innerHTML = elements;
  return Array.from(sent.content.children, (element) => element.id);
}

function redden(element) {
  element?.animate([{ color: RED }, { color: RED, offset: 0.8 }, {}], 2500);
}
