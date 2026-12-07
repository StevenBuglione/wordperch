import { makeBrowse, moveBrowse } from "./browse.js";

import { createLiveView } from "./tv-live.js";
import { closeReaderOptions, readerKey, renderHostedReader } from "./tv-reader.js";

const root = document.querySelector("#browse");
let catalog, show, route, jump, browseState, appliedSearch;
const live = createLiveView(document.querySelector("#screen"), value => Wordperch.act("live-action", JSON.stringify(value)));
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
  const { live: session, ...catalogState } = data.catalog;
  const nextState = JSON.stringify([data.route, data.query, data.queryVersion, catalogState]);
  if (browseState === nextState) {
    live.update(session);
    return;
  }
  browseState = nextState;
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
        useTvKeyboard: true,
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
      "chapterPickerIndex",
    ])
      catalog[key] = data.catalog[key];
    for (const book of catalog.books) show.update(book);
  }
  rememberScreen();
  route = data.route;
  const old = restoreScreen();
  if (data.route === "Search" && data.query !== undefined && appliedSearch !== data.queryVersion) {
    appliedSearch = data.queryVersion;
    catalog.query = data.query;
    show(route, undefined, undefined, 0, {query: data.query});
  } else {
    show(route, old?.focus, undefined, old?.scroll, old);
  }
  live.update(session);
};
window.wordperchReader = function (frame) {
  renderHostedReader(frame, (name) => Wordperch.act(name, ""));
  if (!frame) window.wordperchRestoreFocus?.();
};
window.wordperchBack = function () {
  if (live.back() || closeReaderOptions()) return;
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
