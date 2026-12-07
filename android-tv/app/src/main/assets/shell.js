import { makeBrowse, moveBrowse } from "./browse.js";

const root = document.querySelector("#browse");
let catalog, show, route, jump, focusKey;
const visited = new Map();

function go(destination) {
  Wordperch.open(destination, Number.isInteger(jump) ? jump : -1);
  jump = undefined;
}

window.wordperchRender = function (data) {
  if (!show) {
    catalog = data.catalog;
    show = makeBrowse(
      catalog,
      go,
      (key) => {
        focusKey = key;
        const current = document.activeElement;
        Wordperch.focus(
          (
            current?.getAttribute("aria-label") ||
            current?.textContent ||
            key
          ).slice(0, 150),
        );
      },
      {
        jumpReader: (value) => {
          jump = value;
        },
        extraDestinations: ["Session", "Glasses", "Settings"],
      },
    );
  } else {
    catalog.current = data.catalog.current;
    catalog.books = data.catalog.books;
    catalog.saved = data.catalog.saved;
    for (const book of catalog.books) show.update(book);
  }
  if (route) visited.set(route, { focus: focusKey, scroll: root.scrollTop });
  route = data.route;
  if (data.query !== undefined) catalog.query = data.query;
  const old = visited.get(route);
  show(route, old?.focus, undefined, old?.scroll);
};
window.wordperchBack = function () {
  if (root.querySelector("dialog[open]")) {
    document.activeElement?.dispatchEvent(
      new KeyboardEvent("keydown", {
        key: "Escape",
        bubbles: true,
        cancelable: true,
      }),
    );
  } else if (route === "Home") show?.openDrawer();
  else go("Back");
};
document.addEventListener("keydown", (event) => {
  if (event.defaultPrevented) return;
  const input = document.activeElement?.tagName === "INPUT";
  if (event.key === "Escape" || (!input && event.key === "Backspace")) {
    event.preventDefault();
    window.wordperchBack();
    return;
  }
  if (input && !["ArrowDown", "ArrowUp"].includes(event.key)) return;
  const directions = {
    ArrowLeft: [-1, 0],
    ArrowRight: [1, 0],
    ArrowUp: [0, -1],
    ArrowDown: [0, 1],
  };
  if (directions[event.key]) {
    event.preventDefault();
    moveBrowse(...directions[event.key]);
  }
});
Wordperch.ready();
