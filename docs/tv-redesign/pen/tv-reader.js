// The TV review consumes the same parsed edition, tokens and focus-letter rule as the reading app.
const panel = document.querySelector("#tv-reader");
const $ = (id) => panel.querySelector(id);
let session,
  timer,
  revision = 0,
  jump,
  running = false,
  chapterEnd = false;
let size = 82,
  cache,
  deadline = 0;
const clamp = (n, lo, hi) => Math.max(lo, Math.min(hi, n));
const formatTime = (minutes) =>
  minutes < 1 ? "<1 min" : Math.ceil(minutes) + " min";
const storeKey = (edition) => "wordperch-tv:" + edition;

export function readSaved(edition) {
  try {
    return JSON.parse(localStorage.getItem(storeKey(edition))) || {};
  } catch {
    return {};
  }
}
function persist() {
  if (!session) return;
  const { edition, index, wpm } = session;
  try {
    localStorage.setItem(
      storeKey(edition),
      JSON.stringify({ index, wpm, size }),
    );
  } catch {}
}
function currentChapter() {
  const { sections, index } = session;
  let i = sections.findLastIndex((c) => c.start <= index);
  return Math.max(0, i);
}
function chapterBounds() {
  const i = currentChapter(),
    s = session;
  return [s.sections[i], s.sections[i + 1]?.start ?? s.tokens.length];
}
function paintWord() {
  const { tokens, index, focusParts } = session;
  const [left, center, right] = focusParts(tokens[index].text);
  $("#tv-left").textContent = left;
  $("#tv-pivot").textContent = center;
  $("#tv-right").textContent = right;
  panel.style.setProperty("--word-size", size + "px");
  const width = Math.max($("#tv-left").offsetWidth, $("#tv-right").offsetWidth);
  const scale = Math.min(1, 553 / Math.max(1, width));
  $("#tv-word").style.transform = "translate(-50%, -50%) scale(" + scale + ")";
}
function paint() {
  if (!session) return;
  const { book, tokens, index, wpm } = session;
  const [chapter, end] = chapterBounds(),
    ratio = (index + 1) / tokens.length;
  paintWord();
  panel.classList.toggle("playing", running);
  $("#tv-caption").textContent = book + "   /   " + chapter.title;
  $("#tv-state").textContent = chapterEnd
    ? end === tokens.length
      ? "Book complete"
      : "Chapter complete"
    : "Paused";
  $("#tv-progress").value = ratio;
  const chapterPercent = Math.floor(
    (100 * (index - chapter.start + 1)) / Math.max(1, end - chapter.start),
  );
  $("#tv-stats").textContent =
    chapterPercent +
    "% of chapter · " +
    formatTime((end - index - 1) / wpm) +
    " left     /     " +
    Math.floor(ratio * 100) +
    "% of book · " +
    formatTime((tokens.length - index - 1) / wpm) +
    " left";
  $("#tv-speed").textContent = wpm + " WPM";
  $("#tv-size").textContent = size + " px";
  $("#tv-play").textContent = chapterEnd
    ? end === tokens.length
      ? "Read again"
      : "Next chapter"
    : "Play";
}
function pause() {
  running = false;
  clearTimeout(timer);
  panel.classList.remove("playing");
  persist();
  paint();
}
function advance() {
  if (!running || !session) return;
  const [, end] = chapterBounds();
  if (session.index + 1 >= end) {
    chapterEnd = true;
    pause();
    return;
  }
  session.index++;
  paintWord();
  if (session.index % 32 === 0) persist();
  // Never skip a word to catch up after sleep or a TV loses focus.
  const step = 60000 / session.wpm;
  deadline += step;
  const now = performance.now();
  if (deadline < now - step) deadline = now + step;
  timer = setTimeout(advance, Math.max(0, deadline - now));
}
function toggle() {
  if (!session) return;
  if (running) {
    pause();
    return;
  }
  if (chapterEnd) {
    const [, end] = chapterBounds();
    session.index = end === session.tokens.length ? 0 : end;
    chapterEnd = false;
  }
  running = true;
  paint();
  panel.focus({ preventScroll: true });
  deadline = performance.now() + 60000 / session.wpm;
  timer = setTimeout(advance, 60000 / session.wpm);
}
function speed(change) {
  if (!session) return;
  session.wpm = clamp(session.wpm + change, 100, 2400);
  if (running) {
    clearTimeout(timer);
    deadline = performance.now() + 60000 / session.wpm;
    timer = setTimeout(advance, 60000 / session.wpm);
  } else paint();
  persist();
}
function step(direction) {
  if (!session) return;
  pause();
  chapterEnd = false;
  session.index = clamp(
    session.index + direction,
    0,
    session.tokens.length - 1,
  );
  paint();
  persist();
}
function resize(change) {
  if (session) {
    size = clamp(size + change, 36, 128);
    paint();
    persist();
  }
}
export function closeReader() {
  revision++;
  clearTimeout(timer);
  persist();
  session = undefined;
  running = chapterEnd = false;
  panel.hidden = true;
  panel.classList.remove("playing", "busy");
  document.body.classList.remove("in-reader");
}
export function jumpReader(position) {
  jump = position;
}
export async function openReader(id, exit, contents) {
  closeReader();
  const token = revision,
    override = jump;
  jump = undefined;
  panel.hidden = false;
  panel.classList.add("busy");
  document.body.classList.add("in-reader");
  $("#tv-loading").textContent = "Opening book…";
  panel.focus({ preventScroll: true });
  $("#tv-exit").onclick = exit;
  $("#tv-chapters").onclick = () => contents(session?.index ?? 0);
  try {
    if (cache?.id !== id) {
      const [core, book] = await Promise.all([
        import("./local-library/reader-core.mjs"),
        fetch(
          "local-library/editions/" + encodeURIComponent(id) + ".json",
        ).then((r) => {
          if (!r.ok) throw Error();
          return r.json();
        }),
      ]);
      if (revision !== token) return;
      const tokens = core.readingWords(book.text).tokens;
      if (!tokens.length || !book.sections.length) throw Error();
      cache = { id, book, tokens, focusParts: core.focusParts };
    }
    const { book, tokens, focusParts } = cache;
    const prefs = readSaved(book.edition);
    const safe = (a, f) => (Number.isFinite(a) ? Math.floor(a) : f);
    session = {
      book: book.title,
      edition: book.edition,
      tokens,
      sections: book.sections,
      focusParts,
      index: clamp(
        safe(override, safe(prefs.index, book.index)),
        0,
        tokens.length - 1,
      ),
      wpm: clamp(safe(prefs.wpm, book.wpm || 300), 100, 2400),
    };
    size = clamp(safe(prefs.size, 82), 36, 128);
    panel.classList.remove("busy");
    paint();
    persist();
  } catch {
    if (revision === token)
      $("#tv-loading").textContent = "Book unavailable. Press Back to return.";
  }
}
export function readerKey(e) {
  if (panel.hidden) return false;
  if (["Escape", "Backspace", "BrowserBack"].includes(e.key)) return false;
  if (!session) return true;
  const buttons = [...panel.querySelectorAll("nav button")];
  const item = buttons.indexOf(document.activeElement);
  if (
    !running &&
    item >= 0 &&
    ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"].includes(e.key)
  ) {
    e.preventDefault();
    if (e.key === "ArrowUp") panel.focus({ preventScroll: true });
    else if (e.key !== "ArrowDown")
      buttons[
        clamp(item + (e.key === "ArrowRight" ? 1 : -1), 0, buttons.length - 1)
      ].focus();
    return true;
  }
  if (!running && item < 0 && e.key === "ArrowDown") {
    e.preventDefault();
    $("#tv-play").focus();
    return true;
  }
  const actions = {
    ArrowUp: () => speed(25),
    ArrowDown: () => speed(-25),
    ArrowLeft: () => step(-1),
    ArrowRight: () => step(1),
    Enter: toggle,
    " ": toggle,
    MediaPlayPause: toggle,
    "+": () => resize(4),
    "-": () => resize(-4),
    c: () => $("#tv-chapters").click(),
    C: () => $("#tv-chapters").click(),
  };
  // Tab remains available to keyboard and assistive technology for all labelled controls.
  if (
    e.key === "Enter" &&
    document.activeElement?.tagName === "BUTTON" &&
    panel.contains(document.activeElement)
  )
    return true;
  if (actions[e.key]) {
    e.preventDefault();
    if (!e.repeat || e.key.startsWith("Arrow")) actions[e.key]();
  }
  return true;
}
$("#tv-play").onclick = toggle;
$("#tv-slower").onclick = () => speed(-25);
$("#tv-faster").onclick = () => speed(25);
$("#tv-smaller").onclick = () => resize(-4);
$("#tv-bigger").onclick = () => resize(4);
$("#tv-word").onclick = toggle;
document.addEventListener("visibilitychange", () => {
  if (document.hidden && running) pause();
});
addEventListener("pagehide", () => {
  if (session) pause();
});
