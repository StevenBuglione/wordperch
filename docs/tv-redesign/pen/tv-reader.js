// The TV review consumes the same parsed edition, tokens and focus-letter rule as the reading app.
const panel = document.createElement("section");
panel.id = "tv-reader";
panel.hidden = true;
panel.tabIndex = -1;
panel.setAttribute("aria-label", "One-word TV reader");
panel.innerHTML = `
  <header class="tv-chrome"><p id="tv-caption"></p><h1 id="tv-chapter"></h1></header>
  <p id="tv-loading" role="status"></p>
  <section id="tv-word" aria-label="Reading word"><span id="tv-left"></span><strong id="tv-pivot"></strong><span id="tv-right"></span></section>
  <footer class="tv-chrome">
    <p id="tv-state" role="status"></p>
    <progress id="tv-progress" max="1" aria-label="Book progress"></progress>
    <p id="tv-stats"></p>
    <nav aria-label="Reading controls">
      <button id="tv-play" type="button">Play</button>
      <button id="tv-chapters" type="button">Chapters</button>
      <button id="tv-options" type="button" aria-expanded="false" aria-controls="tv-adjustments">Reading options</button>
      <section id="tv-adjustments" aria-label="Reading options" hidden>
      <button id="tv-slower" type="button" aria-label="Decrease speed">−</button>
      <output id="tv-speed"></output>
      <button id="tv-faster" type="button" aria-label="Increase speed">+</button>
      <button id="tv-smaller" type="button" aria-label="Smaller type">A−</button>
      <button id="tv-bigger" type="button" aria-label="Larger type">A+</button>
      </section>
      <button id="tv-exit" type="button" hidden>Back</button>
    </nav>
  </footer>`;
document.querySelector("#screen").append(panel);
function setOptions(open) {
  $("#tv-adjustments").hidden = !open;
  $("#tv-options").setAttribute("aria-expanded", String(open));
}
export function closeReaderOptions() {
  if (panel.hidden || $("#tv-adjustments").hidden) return false;
  setOptions(false);
  $("#tv-options").focus({preventScroll:true});
  return true;
}
const $ = (id) => panel.querySelector(id);
let session,
  timer,
  revision = 0,
  jump,
  running = false,
  chapterEnd = false;
let size = 96,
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
function drawWord(word, size) {
  const [left, center, right] = word || ["", "", ""];
  $("#tv-left").textContent = left;
  $("#tv-pivot").textContent = center;
  $("#tv-right").textContent = right;
  panel.style.setProperty("--word-size", size + "px");
  const width =
    $("#tv-pivot").offsetWidth +
    2 * Math.max($("#tv-left").offsetWidth, $("#tv-right").offsetWidth);
  const scale = Math.min(1, (panel.clientWidth * 0.91) / Math.max(1, width));
  $("#tv-word").style.transform = "translate(-50%, -50%) scale(" + scale + ")";
}
function paintWord() {
  const { tokens, index, focusParts } = session;
  drawWord(focusParts(tokens[index].text), size);
}
function drawFrame(frame) {
  const {
    book,
    chapter,
    index,
    size,
    wpm,
    count,
    start,
    end,
    playing,
    finished,
    complete,
    word,
    failed,
  } = frame;
  const busy = !word && !failed;
  const wasPlaying = panel.classList.contains("playing");
  const wasBusy = panel.classList.contains("busy");
  panel.classList.toggle("busy", busy);
  panel.classList.toggle("failed", !!failed);
  panel.classList.toggle("playing", !!playing);
  if (word) drawWord(word, size);
  if (playing) {
    if (!wasPlaying) { setOptions(false); }
    if (!wasPlaying) panel.focus({ preventScroll: true });
    return;
  }
  $("#tv-loading").textContent = busy ? "Opening chapter…" : "";
  $("#tv-caption").textContent = book;
  $("#tv-chapter").textContent = chapter || "";
  $("#tv-state").textContent = failed
    ? "Couldn’t open this chapter."
    : complete
      ? "Book complete"
      : finished
        ? "Chapter complete"
        : "";
  $("#tv-progress").hidden = !word;
  $("#tv-progress").value = (index + 1) / Math.max(1, count);
  $("#tv-stats").textContent = word
    ? `${Math.floor((100 * (index - start + 1)) / Math.max(1, end - start))}% of chapter · ${formatTime((end - index - 1) / wpm)} left　 /　 ${Math.floor((100 * (index + 1)) / count)}% of book · ${formatTime((count - index - 1) / wpm)} left`
    : "";
  $("#tv-speed").textContent = wpm + " WPM";
  $("#tv-play").textContent = failed
    ? "Retry"
    : complete
      ? "Read again"
      : finished
        ? "Next chapter"
        : "Play";
  if ((wasPlaying || wasBusy) && !busy)
    $("#tv-play").focus({ preventScroll: true });
}
function paint() {
  if (!session) return;
  const { book, tokens, index, wpm, focusParts } = session;
  const [chapter, end] = chapterBounds();
  drawFrame({
    book,
    chapter: chapter.title,
    index,
    size,
    wpm,
    count: tokens.length,
    start: chapter.start,
    end,
    playing: running,
    finished: chapterEnd,
    complete: chapterEnd && end === tokens.length,
    word: focusParts(tokens[index].text),
  });
}
let host, hostedFrame;
const keys = {
  "tv-play": "reader-start",
  "tv-slower": "reader-speed-down",
  "tv-faster": "reader-speed-up",
  "tv-smaller": "reader-size-down",
  "tv-bigger": "reader-size-up",
  "tv-chapters": "reader-contents",
  "tv-exit": "reader-back",
};
export function renderHostedReader(frame, action) {
  hostedFrame = frame;
  host = frame ? action : undefined;
  panel.hidden = !frame;
  document.body.classList.toggle("in-reader", !!frame);
  if (!frame) return;
  drawFrame(frame);
  if (!panel.contains(document.activeElement)) {
    if (frame.word || frame.failed)
      $("#tv-play").focus({ preventScroll: true });
    else panel.focus({ preventScroll: true });
  }
}
function call(button, local) {
  $(`#${button}`).onclick = () => (host ? host(keys[button]) : local());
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
    size = clamp(size + change, 48, 160);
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
  setOptions(false);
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
  call("tv-play", toggle);
  call("tv-exit", exit);
  call("tv-chapters", () => contents(session?.index ?? 0));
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
    size = clamp(safe(prefs.size, 96), 48, 160);
    panel.classList.remove("busy");
    paint();
    persist();
  } catch {
    if (revision !== token) return;
    drawFrame({
      book: "Wordperch",
      chapter: "Chapter unavailable",
      failed: true,
    });
    $("#tv-play").onclick = () => {
      jump = override;
      void openReader(id, exit, contents);
    };
  }
}
export function readerKey(e) {
  if (panel.hidden) return false;
  if (["Escape", "Backspace", "BrowserBack"].includes(e.key)) return false;
  if (!session && !hostedFrame) return true;
  const playing = host ? hostedFrame.playing : running;
  const buttons = [...panel.querySelectorAll("nav button")].filter(
    (button) => button.getClientRects().length,
  );
  const item = buttons.indexOf(document.activeElement);
  if (
    !playing &&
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
  if (!playing && item < 0 && e.key === "ArrowDown") {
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
    if (!e.repeat || e.key.startsWith("Arrow")) {
      const map = {
        ArrowUp: "reader-speed-up",
        ArrowDown: "reader-speed-down",
        ArrowLeft: "reader-previous",
        ArrowRight: "reader-next",
        Enter: "reader-start",
        " ": "reader-start",
        MediaPlayPause: "reader-start",
        "+": "reader-size-up",
        "-": "reader-size-down",
        c: "reader-contents",
        C: "reader-contents",
      };
      if (host) host(map[e.key]);
      else actions[e.key]();
    }
  }
  return true;
}
$("#tv-options").onclick = () => {
  const open = $("#tv-adjustments").hidden;
  setOptions(open);
  if (open) $("#tv-slower").focus({preventScroll:true});
};
call("tv-play", toggle);
call("tv-slower", () => speed(-25));
call("tv-faster", () => speed(25));
call("tv-smaller", () => resize(-4));
call("tv-bigger", () => resize(4));
call("tv-exit", () => {});
call("tv-chapters", () => {});
$("#tv-word").onclick = () => (host ? host("reader-start") : toggle());
document.addEventListener("visibilitychange", () => {
  if (document.hidden && running) pause();
});
addEventListener("pagehide", () => {
  if (session) pause();
});
