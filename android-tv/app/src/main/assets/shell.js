import { makeBrowse, moveBrowse } from "./browse.js";

import { readerKey, renderHostedReader } from "./tv-reader.js";

const root = document.querySelector("#browse");
let catalog, show, route, jump;
const visited = new Map();
const storagePrefix = "wordperch.tv.navigation.";
function rememberScreen() {
  if (!route || !show) return;
  const snapshot = show.capture();
  if (!snapshot.focus) snapshot.focus = restoreScreen()?.focus;
  visited.set(route, snapshot);
  try {
    localStorage.setItem(storagePrefix + route, JSON.stringify(snapshot));
  } catch {}
}
function restoreScreen() {
  if (visited.has(route)) return visited.get(route);
  try {
    return JSON.parse(localStorage.getItem(storagePrefix + route));
  } catch {
    return null;
  }
}

function go(destination) {
  rememberScreen();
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
        action: (name, data) =>
          Wordperch.act(
            name,
            typeof data === "number"
              ? String(data)
              : JSON.stringify(data ?? null),
          ),
        extraDestinations: ["Session", "Glasses", "Settings"],
      },
    );
  } else {
    catalog.current = data.catalog.current;
    catalog.books = data.catalog.books;
    catalog.saved = data.catalog.saved;
    for (const key of [
      "activity",
      "reply",
      "activeBoard",
      "boardStep",
      "boardSource",
      "boardSaving",
      "boardSaved",
      "connection",
    ])
      catalog[key] = data.catalog[key];
    for (const book of catalog.books) show.update(book);
  }
  rememberScreen();
  route = data.route;
  const old = restoreScreen();
  if (data.query !== undefined) {
    catalog.query = data.query;
    if (old) old.query = data.query;
  }
  show(route, old?.focus, undefined, old?.scroll, old);
};
window.wordperchReader = function (frame) {
  renderHostedReader(frame, (name) => Wordperch.act(name, ""));
  if (!frame) window.wordperchRestoreFocus?.();
};
window.wordperchBack = function () {
  if (document.body.classList.contains("in-reader")) {
    Wordperch.act("reader-back", "");
    return;
  }
  if (show?.closeDrawer()) return;
  if (route === "Home") show?.openDrawer();
  else go("Back");
};
window.wordperchRestoreFocus = function () {
  const preferred = restoreScreen()?.focus;
  if (!preferred || document.activeElement?.dataset.focus) return;
  const target = [...root.querySelectorAll("[data-focus]")].find(
    (node) => node.dataset.focus === preferred,
  );
  target?.focus({ preventScroll: true });
};
document.addEventListener("keydown", (event) => {
  if (event.defaultPrevented || readerKey(event)) return;
  const input = document.activeElement?.tagName === "INPUT";
  if (event.key === "Escape" || (!input && event.key === "Backspace")) {
    event.preventDefault();
    window.wordperchBack();
    return;
  }
  const select = document.activeElement?.tagName === "SELECT";
  if (
    (input && !["ArrowDown", "ArrowUp"].includes(event.key)) ||
    (select && event.key === "Enter")
  )
    return;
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
