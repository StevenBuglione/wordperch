import { createLiveView } from "./tv-live.js";
import { makeBrowse, moveBrowse } from "./browse.js";
import {
  openReader,
  closeReader,
  closeReaderOptions,
  readerKey,
  jumpReader,
  readSaved,
} from "./tv-reader.js";
const localFolder = "local-library/";
const useSample = new URLSearchParams(location.search).get("sample") === "1";
const local =
  !useSample &&
  (await fetch(localFolder + "search.json", { cache: "no-store" })
    .then((response) => (response.ok ? response.json() : null))
    .catch(() => null));
const prefix = local ? localFolder : "";
const doc = await fetch(
  prefix + (local ? "Wordperch-Kavita.pen" : "Wordperch-TV.pen"),
  { cache: "no-store" },
).then((response) => {
  if (!response.ok) throw Error("Could not open the Pen design");
  return response.json();
});
const boards = new Map(
  doc.children
    .flatMap((page) => page.children)
    .filter((n) => n.metadata?.type === "tv-screen")
    .map((n) => [n.metadata.route, n]),
);
const $ = (selector) => document.querySelector(selector);
const stage = $("#stage"),
  controls = $("#controls"),
  photo = $("#scene"),
  toast = $("#toast"),
  results = $("#search-results"),
  searchBox = $("#search-box");
const books = local || [
  ["The Night Atlas", "Eleanor Byrne", "Book", "night-atlas"],
  ["Red Meridian", "Julian Ashe", "Red Meridian", "red-orbit"],
  ["The Shape of Waterways", "Lina Morrow", "Waterways", "river"],
];
let route = "",
  targets = [],
  history = [],
  currentId = "",
  jobTimer,
  toastTimer,
  previewTimer,
  pending = false,
  query = "";
let captionTimer,
  guideRunning = false;
let savedNote = sessionStorage.getItem("wp-review-note") === "yes",
  savedBoard = sessionStorage.getItem("wp-review-board") === "yes";
if (local) {
  $("#search-box small").textContent =
    "Search the " + books.length + " titles in your Kavita library.";
  $("#review p").textContent =
    "This read-only snapshot shows your Kavita catalog and saved Wordperch notes and boards. Use arrows, Enter and Back to explore.";
  const links = [
    "Home",
    "Library",
    "Saved",
    "Notebook",
    "All notes",
    "Needs review",
    "Boards",
    "Search",
  ];
  $("#scenario").replaceChildren(...links.map((name) => new Option(name)));
  document.body.classList.add("library-review");
}
function fit() {
  const { clientWidth: width, clientHeight: height } = $("#screen");
  const scale = Math.min(width / 1280, height / 720);
  stage.style.position = "absolute";
  stage.style.left = (width - 1280 * scale) / 2 + "px";
  stage.style.top = (height - 720 * scale) / 2 + "px";
  stage.style.transformOrigin = "0 0";
  stage.style.transform = "scale(" + scale + ")";
}
addEventListener("resize", fit);
fit();
function status(message) {
  clearTimeout(toastTimer);
  toast.textContent = message;
  toast.hidden = false;
  toastTimer = setTimeout(() => (toast.hidden = true), 2800);
}
const chapterIndex = local
  ? await fetch(prefix + "chapters.json", { cache: "no-store" }).then((r) =>
      r.ok ? r.json() : {},
    )
  : {};
const catalog =
  local &&
  (await fetch(prefix + "browse.json", { cache: "no-store" })
    .then((r) => (r.ok ? r.json() : null))
    .catch(() => null));
function reviewAction(name, value) {
  if (name === "connect" || name === "connect-retry")
    status("The local review uses a captured library.");
  if (name === "scenario") act(value);
  if (name === "note-back") {
    if (history.at(-1)?.route === value) back();
    else go(value, "note-source", false);
  }
}
const browseRoot = $("#browse");
const reviewCatalog = catalog || { books: [], saved: [] };
const showBrowse = makeBrowse(
  reviewCatalog,
  (dest) => (dest === "Back" ? back() : go(dest)),
  (id) => {
    currentId = id;
  },
  {
    readSaved,
    jumpReader,
    action: reviewAction,
  },
);
if (local)
  $("#review").hidden = !new URLSearchParams(location.search).has("review");
// An explicit review scene demonstrates the shared display without a connected microphone.
const liveReview = createLiveView(document.querySelector("#screen"), ({action}) => {
  if (action === "dismiss") liveReview.update(null);
  else {
    const save = action === "save";
    liveExample.draft.state = save ? "saved" : "draft";
    liveExample.draft.receipt = save ? "Saved to Dune, Chapter 3 · Preview" : "Save undone · Preview";
    liveReview.update(liveExample);
  }
});
const liveExample = {
  id: "preview", version: 1, open: true, name: "Jeff", stage: "answer", book: "Dune", chapter: "Chapter 3",
  caption: "I’ve drafted your thought. Say “save it” when you’re ready.",
  draft: {headline: "Jessica’s choice", body: "My reading: Jessica’s choices show how much she is willing to risk for Paul.", state: "draft"},
  source: "Sample scene. In a live conversation, this opens the exact passage from your edition.",
  history: [{question: "Help me make a note about Jessica’s choice.", reply: "I’ll keep your interpretation and attach the passage."}],
};
const shelfPages = new Map();
const spotlight = $("#episode-preview");
const railPages = new Map();
for (const board of boards.values()) {
  const cards = (board.children || []).filter((n) => n.metadata?.episode);
  if (!cards.length) continue;
  const id = board.metadata.route.split(" ")[2];
  if (!railPages.has(id)) railPages.set(id, []);
  railPages.get(id).push({ route: board.metadata.route, cards });
}
function showEpisode(data) {
  const { title, part, book, section, asset, teaser, start, end, edition } =
    data;
  const saved = readSaved(edition);
  const index = Number.isFinite(saved.index) ? saved.index : data.index;
  const wpm = Math.max(100, Number(saved.wpm) || data.wpm || 300);
  const resumed = index > start && index < end;
  spotlight.querySelector("img").src = prefix + "assets/" + asset + ".webp";
  spotlight.querySelector(".episode-series").textContent =
    book + "   /   " + part;
  spotlight.querySelector("h1").textContent = title;
  spotlight.querySelector(".episode-teaser").textContent = teaser;
  const minutes = Math.max(
    1,
    Math.ceil((end - (resumed ? index : start)) / wpm),
  );
  spotlight.querySelector(".episode-meta").textContent =
    section +
    "   ·   " +
    (resumed
      ? "Continue reading   ·   " + minutes + " min left"
      : minutes + " min read");
  spotlight.hidden = false;
}
function openChapterRail(id, index) {
  const pages = railPages.get(id);
  if (pages) {
    const page = pages.find((p) =>
      p.cards.some(
        ({ metadata: { episode: e } }) => index >= e.start && index < e.end,
      ),
    );
    if (page) {
      const card = page.cards.find(
        ({ metadata: { episode: e } }) => index >= e.start && index < e.end,
      );
      return go(page.route, card.id);
    }
    // Front matter, dividers and appendices are still addressable.
    shelfPages.set(
      id,
      Math.max(
        0,
        Math.floor(chapterIndex[id].findLastIndex((s) => s.start <= index) / 5),
      ),
    );
    return go("All sections " + id);
  }
  shelfPages.set(
    id,
    Math.max(
      0,
      Math.floor(chapterIndex[id].findLastIndex((s) => s.start <= index) / 5),
    ),
  );
  go("TV contents " + id);
}
function positions(node, x = 0, y = 0) {
  let found = [];
  for (const item of node.children || []) {
    const nx = x + (item.x || 0),
      ny = y + (item.y || 0);
    if (item.metadata?.type === "tv-action")
      found.push({ ...item, x: nx, y: ny });
    else if (item.type !== "ref") found.push(...positions(item, nx, ny));
  }
  return found;
}
function select(target, preventScroll = true) {
  if (!target) return;
  targets.forEach((t) => t.el.classList.toggle("focused", t === target));
  currentId = target.n.id;
  target.el.focus({ preventScroll });
}
function resolved(r) {
  if (local) return r === "Shelf 1" ? "Library" : r;
  if (r === "Library") return "Shelf 1";
  if (r === "Notebook" && savedNote) return "Notebook saved";
  if (r === "Boards" && savedBoard) return "Boards saved";
  return r;
}
function scenarioFor(route, board) {
  const kind = /^(Quiz|Answer|Review) /.test(route)
    ? "Chapter quiz"
    : /^(Draft|Filed|Note$|Original$)/.test(route)
      ? "Notebook"
      : /^(Pending|Portrait|Image failed|Scope|Consent|Audio lost|Offline|Characters|Ada|Family source|Recap|Passage|Pause)/.test(
            route,
          )
        ? "Session"
        : "";
  if (!kind || !board || catalog) return null;
  const actions = positions(board)
    .filter((n) => n.y > 95)
    .map((n, index) => ({
      label: n.metadata.label,
      go: n.metadata.action,
      index,
    }));
  const labels = new Set(actions.map((a) => a.label));
  const flat = (node) =>
    node.type === "text" && typeof node.content === "string"
      ? [node.content]
      : (node.children || []).flatMap(flat);
  const copy = (board.children || [])
    .filter((n) => Number(n.y || 0) > 88)
    .flatMap(flat)
    .map((s) => s.trim())
    .filter((s) => s && !labels.has(s));
  // Text is taken from the scenario, with live buttons supplied by the common renderer.
  const meta = copy.shift() || "";
  const title =
    (/^Quiz /.test(route) ? copy.splice(1, 1)[0] : copy.shift()) || board.name;
  return { area: kind, title, meta, copy: [...new Set(copy)], actions, question: /^Quiz /.test(route) };
}
function go(next, restore = "", push = true, scroll, snapshot) {
  closeReader();
  next = resolved(next);
  reviewCatalog.chapterPickerIndex = undefined;
  const board = boards.get(next);

  const book = /^(?:Edition|Book notes|Book boards) (\d+)$/;
  const sameBookSections = book.exec(route)?.[1] && book.exec(route)[1] === book.exec(next)?.[1];
  if (push && route && route !== next && !sameBookSections)
    history.push({
      route,
      id: currentId,
      query,
      scroll: browseRoot.hidden ? undefined : browseRoot.scrollTop,
      snapshot: browseRoot.hidden ? undefined : showBrowse?.capture(),
    });
  clearTimeout(previewTimer);
  clearTimeout(captionTimer);
  const edition = /^(?:TV contents|All sections) (\d+)$/.exec(next)?.[1];
  spotlight.hidden = true;
  const toc = chapterIndex[edition] || [];
  const shelf = shelfPages.get(edition) || 0;
  const match = /^Recap ([1-3])$/.exec(next);
  const fromPause = route.startsWith("Pause ");
  if (match && !/^Recap [1-3]$/.test(route) && !fromPause)
    guideRunning = push && !restore;
  if (!match) guideRunning = false;
  const changed = route !== next;
  route = next;
  if (local)
    window.history.replaceState(null, "", "#" + encodeURIComponent(route));
  toast.hidden = true;
  results.hidden = true;
  if (next !== "Search") query = "";
  const rail = railPages.get(next.split(" ")[2])?.find((p) => p.route === next);
  const episode =
    rail &&
    (
      (restore && rail.cards.find((c) => c.id === restore)) ||
      (!restore && rail.cards[0])
    )?.metadata.episode;
  reviewCatalog.scenario = scenarioFor(next, board);
  const browsing =
    (catalog || reviewCatalog.scenario) &&
    showBrowse(next, restore, episode, scroll, snapshot);
  document.body.classList.toggle("in-browse", !!browsing);
  if (browsing) {
    controls.replaceChildren();
    targets = [];
    $("#announce").textContent = board?.name || next;
    document.title = (board?.name || next) + " · Wordperch";
    runScenario(next, match, fromPause, restore);
    return;
  }
  const reader = /^TV read (\d+)$/.exec(next);
  if (reader && local) {
    controls.replaceChildren();
    targets = [];
    void openReader(reader[1], back, (index) =>
      openChapterRail(reader[1], index),
    );
    return;
  }
  if (!board) return go("Home", "", false);
  const src = prefix + "frames/" + board.id + ".webp";
  photo.src = src;
  photo.alt = board.name;
  photo.classList.remove("enter");
  if (changed) {
    void photo.offsetWidth;
    photo.classList.add("enter");
  }
  controls.replaceChildren();
  targets = positions(board).flatMap((n) => {
    const slot = /^TV chapter slot (\d+)$/.exec(n.metadata.action);
    let entry;
    if (slot) {
      entry = toc[shelf * 5 + Number(slot[1])];

      if (entry)
        n.metadata = {
          ...n.metadata,
          label: entry.title,
          action: "TV jump " + edition + " " + entry.start,
        };
    }
    if (
      (slot && !entry) ||
      (n.metadata.action === "TV previous" && shelf === 0) ||
      (n.metadata.action === "TV next" && (shelf + 1) * 5 >= toc.length)
    ) {
      // Cover inactive pagination artwork with the screen background.
      const mask = document.createElement("i");
      Object.assign(mask.style, {
        position: "absolute",
        left: n.x - 2 + "px",
        top: n.y - 2 + "px",
        width: n.width + 4 + "px",
        height: n.height + 4 + "px",
        background: "#101115",
      });
      controls.append(mask);
      return [];
    }
    const el = document.createElement("button"),
      t = { n, el };
    el.className = "target";
    if (entry) {
      el.classList.add("chapter-row");
      const number = document.createElement("small");
      number.textContent = String(shelf * 5 + Number(slot[1]) + 1).padStart(
        2,
        "0",
      );
      const title = document.createElement("span");
      title.textContent = entry.title;
      el.append(number, title);
    }
    el.setAttribute("aria-label", n.metadata.label);
    el.title = n.metadata.label;
    Object.assign(el.style, {
      left: n.x + "px",
      top: n.y + "px",
      width: n.width + "px",
      height: n.height + "px",
    });
    el.style.setProperty(
      "--radius",
      (typeof n.cornerRadius === "number" ? n.cornerRadius : 12) + "px",
    );
    el.style.setProperty("--image", "url(" + src + ")");
    el.style.setProperty("--crop", -n.x + "px " + -n.y + "px");
    el.onfocus = () => {
      targets.forEach((v) => v.el.classList.toggle("focused", v === t));
      currentId = n.id;
      if (n.metadata.episode) showEpisode(n.metadata.episode);
      clearTimeout(previewTimer);
      if (n.metadata.preview && n.metadata.preview !== route) {
        previewTimer = setTimeout(() => go(n.metadata.preview, "", false), 210);
      }
    };
    el.onpointermove = () => {
      if (currentId !== n.id) select(t);
    };
    el.onclick = () => {
      select(t);
      if (n.metadata.jumpFocus !== undefined) {
        const dest = boards.get(n.metadata.action);
        const card = dest.children.find(
          (b) => b.metadata?.chapterStart === n.metadata.jumpFocus,
        );
        return go(n.metadata.action, card?.id);
      }
      act(n.metadata.action);
    };
    controls.append(el);
    return t;
  });
  const choice =
    targets.find((t) => t.n.id === restore) ||
    targets.find((t) => t.n.metadata.initial) ||
    targets.find((t) => t.n.y > 95) ||
    targets[0];
  const firstEpisode = targets.find((t) => t.n.metadata.episode);
  if (firstEpisode) {
    for (const { n } of targets.filter((t) => t.n.metadata.episode)) {
      const still = new Image();
      still.src = prefix + "assets/" + n.metadata.episode.asset + ".webp";
    }
    showEpisode(firstEpisode.n.metadata.episode);
  }
  select(choice);
  $("#announce").textContent = board?.name || next;
  document.title = board.name + " · Wordperch review";

  if (next === "Search" && query) showResults(restore);
  runScenario(next, match, fromPause, restore);
}
function runScenario(next, match, fromPause, restore) {
  if (match && (guideRunning || fromPause) && !restore) {
    guideRunning = true;
    const n = Number(match[1]);
    captionTimer = setTimeout(() => {
      if (route !== next) return;
      if (n < 3) go("Recap " + (n + 1), "", false);
      else {
        guideRunning = false;
        status("Chapter recap complete");
      }
    }, 9500);
  }
  if (next === "Pending" && !pending) {
    pending = true;
    clearTimeout(jobTimer);
    jobTimer = setTimeout(() => {
      pending = false;
      if (route === "Pending") go("Portrait", "", false);
      else status("Mara’s portrait is ready. Open it from Characters.");
      portraitReady = true;
    }, 3500);
  }
}
let portraitReady = false;
function back() {
  if (!results.hidden) {
    query = "";
    results.hidden = true;
    select(targets.find((t) => t.n.metadata.action === "Input"));
    return;
  }
  const prior = history.pop();
  if (prior) {
    go(prior.route, prior.id, false, prior.scroll, prior.snapshot);
    if (route === "Search" && prior.query && browseRoot.hidden) {
      query = prior.query;
      showResults(prior.id);
    }
  } else go("Home", "", false);
}
function act(a) {
  if (a === "TV previous" || a === "TV next") {
    const id = route.split(" ").at(-1);
    shelfPages.set(id, (shelfPages.get(id) || 0) + (a === "TV next" ? 1 : -1));
    return go(route, currentId, false);
  }
  const episode = /^TV episode (\d+) (\d+)$/.exec(a);
  if (episode) {
    const e = targets.find((t) => t.n.metadata.action === a).n.metadata.episode;
    const saved = readSaved(e.edition);
    const index = Number.isFinite(saved.index) ? saved.index : e.index;
    jumpReader(index >= e.start && index < e.end ? index : e.start);
    return go("TV read " + episode[1]);
  }
  const jump = /^TV jump (\d+) (\d+)$/.exec(a);
  if (jump) {
    jumpReader(Number(jump[2]));
    return go("TV read " + jump[1]);
  }
  switch (a) {
    case "Back":
      return back();
    case "Input":
      $("#query").value = query;
      searchBox.showModal();
      $("#query").focus();
      return;
    case "Pending":
      return go(portraitReady ? "Portrait" : "Pending");
    case "Cancel portrait":
      clearTimeout(jobTimer);
      pending = false;
      portraitReady = false;
      go("Characters", "", false);
      return status("Portrait request cancelled");
    case "Save note":
      savedNote = true;
      sessionStorage.setItem("wp-review-note", "yes");
      go("Filed");
      return status("Filed in The Night Atlas · Chapter 3 · Ideas");
    case "Save board":
      savedBoard = true;
      sessionStorage.setItem("wp-review-board", "yes");
      go("Boards");
      return status("Mara Vale saved to Boards");
    default:
      return go(a);
  }
}
function move(dx, dy) {
  if (guideRunning) {
    clearTimeout(captionTimer);
    guideRunning = false;
  }
  const from = targets.find((t) => t.n.id === currentId);
  if (!from) return;
  if (dx && from.n.metadata.episode) {
    const id = route.split(" ")[2];
    const pages = railPages.get(id);
    const index = pages.findIndex((p) => p.route === route);
    const cards = pages[index].cards;
    const edge = dx > 0 ? cards.at(-1) : cards[0];
    if (edge.id === from.n.id) {
      const next = pages[index + dx];
      if (next)
        go(next.route, (dx > 0 ? next.cards[0] : next.cards.at(-1)).id, false);
      return;
    }
  }
  const point = (t) => [t.n.x + t.n.width / 2, t.n.y + t.n.height / 2],
    [x, y] = point(from);
  const candidates = targets
    .filter((t) => t !== from)
    .map((t) => {
      const [tx, ty] = point(t);
      const along = (tx - x) * dx + (ty - y) * dy;
      const cross = Math.abs((ty - y) * dx - (tx - x) * dy);
      const overlap = dx
        ? Math.min(from.n.y + from.n.height, t.n.y + t.n.height) -
          Math.max(from.n.y, t.n.y)
        : Math.min(from.n.x + from.n.width, t.n.x + t.n.width) -
          Math.max(from.n.x, t.n.x);
      return {
        t,
        along,
        score: (overlap > 0 ? 0 : 10000) + along + cross * 0.8,
      };
    })
    .filter((o) => o.along > 1)
    .sort((a, b) => a.score - b.score);
  if (candidates.length) select(candidates[0].t);
}
function showResults(restore = "") {
  results.replaceChildren();
  results.hidden = false;
  const matches = books.filter((b) =>
    query
      .toLowerCase()
      .trim()
      .split(/\s+/)
      .every((q) =>
        (b[0] + " " + b[1] + " " + (b[4] || "") + " " + (b[5] || ""))
          .toLowerCase()
          .includes(q),
      ),
  );
  const heading = document.createElement("h2");
  heading.textContent =
    matches.length +
    " " +
    (matches.length === 1 ? "match" : "matches") +
    " for “" +
    query +
    "”";
  results.append(heading);
  for (const [title, author, dest, asset] of matches) {
    const b = document.createElement("button");
    b.className = "found";
    if (local && asset) {
      const cover = document.createElement("img");
      cover.src = prefix + "assets/" + asset + ".webp";
      cover.alt = "";
      b.append(cover);
    } else if (asset) {
      b.style.backgroundImage =
        "linear-gradient(transparent,#05080ccc),url(assets/" + asset + ".webp)";
    }
    b.append(document.createTextNode(title + (author ? " · " + author : "")));
    b.dataset.route = dest;
    b.onfocus = () => {
      currentId = "result:" + dest;
    };
    b.onclick = () => go(dest);
    results.append(b);
  }
  if (!matches.length) {
    const p = document.createElement("p");
    p.textContent = "Try another title or author.";
    results.append(p);
  }
  const edit = document.createElement("button");
  edit.className = "found";
  edit.style.cssText =
    "width:auto;height:auto;padding:12px 22px;background:#263037;display:block;margin-top:16px";
  edit.textContent = "Edit search";
  edit.onclick = () => act("Input");
  results.append(edit);
  const buttons = [...results.querySelectorAll("button")];
  (
    buttons.find((b) => "result:" + b.dataset.route === restore) || buttons[0]
  )?.focus();
}
searchBox.querySelector("form").onsubmit = (e) => {
  e.preventDefault();
  query = $("#query").value.trim();
  searchBox.close();
  if (query) showResults();
  else go("Search", "", false);
};
searchBox.querySelector("[value=cancel]").onclick = () => searchBox.close();
document.addEventListener("keydown", (e) => {
  if (searchBox.open || $("#review").open || readerKey(e)) return;
  if (
    document.activeElement?.matches("#browse input,#browse select") &&
    ["ArrowLeft", "ArrowRight", "Backspace", "Enter"].includes(e.key)
  )
    return;
  const arrows = {
    ArrowLeft: [-1, 0],
    ArrowRight: [1, 0],
    ArrowUp: [0, -1],
    ArrowDown: [0, 1],
  };
  if (e.key === "Escape" || e.key === "Backspace") {
    e.preventDefault();
    if (closeReaderOptions() || liveReview.back()) return;
    if (!browseRoot.hidden && showBrowse.closeDrawer()) return;
    if (!browseRoot.hidden && route === "Home") showBrowse.openDrawer();
    else back();
    return;
  }
  if (!results.hidden) {
    if (document.activeElement?.closest("#search-results") && arrows[e.key]) {
      e.preventDefault();
      const all = [...results.querySelectorAll("button")],
        k = all.indexOf(document.activeElement);
      all[
        Math.max(
          0,
          Math.min(
            all.length - 1,
            k + (e.key === "ArrowRight" || e.key === "ArrowDown" ? 1 : -1),
          ),
        )
      ].focus();
    }
    return;
  }
  if (arrows[e.key]) {
    e.preventDefault();
    if (!browseRoot.hidden) moveBrowse(...arrows[e.key]);
    else move(...arrows[e.key]);
  }
});
$("#start").onclick = () => {
  const r = $("#scenario").value;
  $("#review").open = false;
  go(r);
};
$("#restart").onclick = () => {
  sessionStorage.removeItem("wp-review-board");
  sessionStorage.removeItem("wp-review-note");
  savedNote = savedBoard = portraitReady = pending = false;
  clearTimeout(jobTimer);
  history = [];
  query = "";
  $("#review").open = false;
  go("Home", "", false);
};
const initial = decodeURIComponent(location.hash.slice(1));
go(initial || "Home");
if (new URLSearchParams(location.search).get("live") === "preview") liveReview.update(liveExample);
addEventListener("hashchange", () => {
  const destination = decodeURIComponent(location.hash.slice(1));
  if (destination && destination !== route) go(destination);
});
