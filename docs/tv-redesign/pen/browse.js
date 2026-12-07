// Scrollable TV compositions use the same private edition IDs and destinations as Pen.
import { readSaved, jumpReader } from "./tv-reader.js";

const root = document.querySelector("#browse");
const asset = (name) =>
  "local-library/assets/" + encodeURIComponent(name) + ".webp";
function el(tag, cls, text) {
  const node = document.createElement(tag);
  if (cls) node.className = cls;
  if (text) node.textContent = text;
  return node;
}
function picture(name) {
  const node = el("img");
  node.alt = "";
  node.loading = "lazy";
  if (name) node.src = asset(name);
  return node;
}
function btn(text, key, run, cls = "") {
  const n = el("button", cls, text);
  n.type = "button";
  n.dataset.focus = key;
  n.onclick = run;
  return n;
}
function band(n) {
  n.dataset.band = "";
  return n;
}
const formatGenre = (s) => s.replace(/(^|\s)\S/g, (c) => c.toUpperCase());
function rail(title, nodes, style = "") {
  if (!nodes.length) return;
  const section = el("section", "wp-section " + style);
  const head = el("div", "wp-shelfhead");
  head.append(el("h2", "", title));
  const row = band(el("div", "wp-row"));
  row.setAttribute("aria-label", title);
  const nav = el("div", "wp-railnav");
  for (const [step, name] of [
    [-1, "Previous"],
    [1, "Next"],
  ]) {
    const b = btn(step < 0 ? "‹" : "›", title + name, () => {
      const cards = Array.from(row.children);
      const bounds = row.getBoundingClientRect();
      const target =
        step > 0
          ? cards.find(
              (n) => n.getBoundingClientRect().right > bounds.right + 2,
            )
          : cards.findLast(
              (n) => n.getBoundingClientRect().left < bounds.left - 2,
            );
      if (target) {
        target.focus({ preventScroll: true });
        target.scrollIntoView({ block: "nearest", inline: "nearest" });
      }
    });
    b.setAttribute("aria-label", name + " in " + title);
    b.tabIndex = -1;
    nav.append(b);
  }
  head.append(nav);
  row.append(...nodes);
  section.append(head, row);
  root.append(section);
  const limits = () => {
    const max = row.scrollWidth - row.clientWidth;
    nav.hidden = max < 2;
    nav.firstChild.disabled = row.scrollLeft < 2;
    nav.lastChild.disabled = row.scrollLeft >= max - 2;
  };
  row.onscroll = limits;
  requestAnimationFrame(limits);
  return section;
}
function poster(book, go, key) {
  const b = btn("", key + book.id, () => go("Edition " + book.id), "wp-poster");
  const art = el("span", "wp-covertile");
  if (book.cover) art.append(picture(book.cover));
  else art.append(el("strong", "", book.title));
  b.append(art, el("strong", "", book.title), el("small", "", book.author));
  return b;
}
function savedItem(record, go) {
  const b = btn("", record.route, () => go(record.route), "wp-record");
  if (record.art) b.append(picture(record.art));
  b.append(
    el("small", "", record.kind),
    el("strong", "", record.title),
    el("span", "", [record.book, record.chapter].filter(Boolean).join(" · ")),
  );
  return b;
}
function position(book) {
  const saved = book.edition ? readSaved(book.edition) : {};
  return {
    index: saved.index ?? book.index ?? 0,
    wpm: saved.wpm || book.wpm || 300,
  };
}

export function makeBrowse(catalog, go, onFocus) {
  const lookup = new Map(catalog.books.map((b) => [b.id, b]));
  const railState = new Map();
  root.addEventListener("focusin", (e) => {
    if (e.target.dataset.focus) onFocus(e.target.dataset.focus);
  });
  function show(route, restore, episode, scroll) {
    root.onscroll = null;
    const match = /^(Edition|TV contents) (\d+)(?: \/ \d+)?$/.exec(route);
    const book = match && lookup.get(match[2]);
    const home = route === "Home",
      library = route === "Library",
      saved = route === "Saved";
    const detail = !!book && (match[1] === "Edition" || !!book.parts?.length);
    if (!(home || library || saved || detail)) {
      root.hidden = true;
      return false;
    }
    root.hidden = false;
    root.replaceChildren();
    root.scrollTop = 0;
    const nav = band(el("nav", "wp-nav"));
    nav.setAttribute("aria-label", "Main navigation");
    const brand = btn("Wordperch", "brand", () => go("Home"), "wp-brand");
    brand.prepend(el("span", "wp-mark", "W"));
    nav.append(brand);
    for (const [name, symbol] of [
      ["Home", "⌂"],
      ["Library", "▤"],
      ["Saved", "◇"],
      ["Search", "⌕"],
    ]) {
      const b = btn(name, "nav-" + name, () => go(name), "wp-navitem");
      const active = name === (detail ? "Library" : route);
      if (active) b.setAttribute("aria-current", "page");
      const glyph = el("span", "wp-glyph", symbol);
      glyph.setAttribute("aria-hidden", "true");
      b.prepend(glyph);
      nav.append(b);
    }
    root.append(nav);
    const featured = home
      ? lookup.get(catalog.current) || catalog.books[0]
      : book;
    function posters(title, books) {
      return rail(
        title,
        books.map((b) => poster(b, go, title)),
      );
    }
    let initial, directChapter;
    if (featured) {
      const pos = position(featured);
      const chapters = featured.parts?.flatMap((p) => p.chapters) || [];
      const active = chapters.find(
        (c) => pos.index >= c.start && pos.index < c.end,
      );
      const artwork = home
        ? featured.feature
        : featured.backdrop || featured.feature;
      const hero = el(
        "section",
        "wp-hero" +
          (home ? " wp-homehero" : " wp-bookhero") +
          (!artwork ? " wp-plainhero" : ""),
      );
      if (artwork) {
        const image = picture(artwork);
        image.loading = "eager";
        image.fetchPriority = "high";
        hero.append(image);
      } else if (featured.cover) hero.append(picture(featured.cover));
      const inner = el("div", "wp-herocopy");
      inner.append(
        el("p", "wp-byline", featured.author || "From your library"),
      );
      const title = el(
        "h1",
        featured.title.length <= 7 ? "wp-lockup" : "",
        featured.title,
      );
      inner.append(title);
      const meta = [
        formatGenre(
          featured.genres.find((g) => g !== "fiction") ||
            featured.genres[0] ||
            "",
        ),
      ];
      if (chapters.length) meta.push(chapters.length + " chapters");
      if (featured.wordCount && pos.index)
        meta.push(
          Math.floor((100 * pos.index) / featured.wordCount) + "% read",
        );
      inner.append(el("p", "wp-meta", meta.filter(Boolean).join("　·　")));
      if (active || chapters[0])
        inner.append(el("p", "wp-logline", (active || chapters[0]).teaser));
      const actions = band(el("div", "wp-actions"));
      const progress = active?.section || featured.current;
      const primary = featured.edition
        ? pos.index && progress
          ? "Resume " + progress
          : "Read on TV"
        : "Open book notes";
      initial = btn(
        primary,
        "hero-primary",
        () => go((featured.edition ? "TV read " : "Book notes ") + featured.id),
        "wp-primary",
      );
      if (featured.edition) {
        const play = el("span", "wp-play");
        play.setAttribute("aria-hidden", "true");
        initial.prepend(play);
      }
      actions.append(initial);
      if (home)
        actions.append(
          btn(
            "Book details",
            "hero-details",
            () => go("Edition " + featured.id),
            "wp-secondary",
          ),
        );
      else if (featured.edition)
        actions.append(
          btn(
            "Contents",
            "contents",
            () =>
              go(
                (chapters.length ? "All sections " : "TV contents ") +
                  featured.id,
              ),
            "wp-secondary",
          ),
        );
      inner.append(actions);
      hero.append(inner);
      root.append(hero);
    }
    if (home) {
      const fiction = catalog.books.filter((b) =>
        b.genres.some((g) =>
          [
            "fiction",
            "science fiction",
            "fantasy",
            "horror",
            "thriller",
          ].includes(g),
        ),
      );
      posters("Fiction in your library", fiction);
      posters(
        "History & biography",
        catalog.books.filter((b) =>
          b.genres.some((g) => ["history", "biography & memoir"].includes(g)),
        ),
      );
      for (const genre of ["religion", "computing"])
        posters(
          formatGenre(genre),
          catalog.books.filter((b) => b.genres.includes(genre)),
        );
    } else if (library) {
      root.append(el("h1", "wp-page-title", "Library"));
      posters("All books", catalog.books);
      for (const genre of [
        ...new Set(catalog.books.flatMap((b) => b.genres)),
      ].sort())
        posters(
          formatGenre(genre),
          catalog.books.filter((b) => b.genres.includes(genre)),
        );
    } else if (saved) {
      root.append(el("h1", "wp-page-title", "Saved"));
      const shortcuts = band(el("div", "wp-actions wp-shortcuts"));
      for (const name of ["Notebook", "Boards"])
        shortcuts.append(btn(name, name, () => go(name), "wp-secondary"));
      root.append(shortcuts);
      rail(
        "Visual boards",
        catalog.saved
          .filter((r) => r.kind !== "Note")
          .map((r) => savedItem(r, go)),
      );
      rail(
        "Notebook",
        catalog.saved
          .filter((r) => r.kind === "Note")
          .map((r) => savedItem(r, go)),
      );
    } else if (detail) {
      const parts = book.parts || [];
      if (parts.length) {
        const pos = position(book);
        const chapterBar = el("header", "wp-chapterbar");
        chapterBar.append(el("b", "", book.title));
        root.append(chapterBar);
        const at = episode?.start ?? pos.index;
        const activePart = parts.findIndex((p) =>
          p.chapters.some((c) => at >= c.start && at < c.end),
        );
        const selected = episode
          ? activePart
          : (railState.get(book.id) ?? activePart);
        let which = Math.max(0, selected);
        const tabs = band(el("div", "wp-parts"));
        tabs.setAttribute("aria-label", "Book parts");
        const draw = () => {
          tabs
            .querySelectorAll("button")
            .forEach((b, i) =>
              b.setAttribute("aria-pressed", String(which === i)),
            );
          const cards = parts[which].chapters.map((c) => {
            const isCurrent = pos.index >= c.start && pos.index < c.end;
            const minutes = Math.max(
              1,
              Math.ceil((c.end - (isCurrent ? pos.index : c.start)) / pos.wpm),
            );
            const b = btn(
              "",
              "chapter-" + c.start,
              () => {
                jumpReader(isCurrent ? pos.index : c.start);
                go("TV read " + book.id);
              },
              "wp-episode",
            );
            const art = el("span", "wp-episodeart");
            art.append(picture(c.asset));
            if (isCurrent) {
              const p = el("progress");
              p.max = c.end - c.start;
              p.value = pos.index - c.start;
              p.setAttribute("aria-label", "Chapter progress");
              art.append(p);
            }
            b.append(
              art,
              el(
                "small",
                "",
                c.section +
                  "   ·   " +
                  minutes +
                  (isCurrent ? " min left" : " min"),
              ),
              el("strong", "", c.title),
              el("span", "wp-teaser", c.teaser),
            );
            return b;
          });
          const previous = root.querySelector(".chapter-section");
          const shelf = rail("Chapters", cards, "chapter-section");
          if (previous) {
            previous.replaceWith(shelf);
          } else chapterBar.after(shelf);
          directChapter = cards.find(
            (b) => b.dataset.focus === "chapter-" + episode?.start,
          );
        };
        parts.forEach((p, i) =>
          tabs.append(
            btn(
              p.name,
              "part-" + i,
              () => {
                which = i;
                railState.set(book.id, i);
                draw();
              },
              "wp-part",
            ),
          ),
        );
        chapterBar.append(tabs);
        draw();
        const heroHeight = () => root.querySelector(".wp-hero").offsetHeight;
        root.onscroll = () =>
          chapterBar.classList.toggle(
            "wp-pinned",
            root.scrollTop > heroHeight() * 0.45,
          );
      }
      rail(
        "Cast",
        (book.people || []).map((p) => {
          const b = btn(
            "",
            "cast-" + p.id,
            () => go("Cast " + book.id + " / " + p.id),
            "wp-person",
          );
          b.append(
            picture(p.image),
            el("strong", "", p.name),
            el("small", "", p.role),
          );
          return b;
        }),
      );
      const material = catalog.saved
        .filter((r) => book.boards?.includes(r.route.slice(6)))
        .map((r) => savedItem(r, go));
      for (const [name, route] of [
        ["Book notebook", "Book notes "],
        ["All boards", "Book boards "],
      ])
        material.push(
          savedItem(
            {
              route: route + book.id,
              title: name,
              kind: "Collection",
              book: book.title,
            },
            go,
          ),
        );
      rail("Inside the book", material);
      posters(
        "Related books",
        catalog.books.filter(
          (b) =>
            b.id !== book.id && b.genres.some((g) => book.genres.includes(g)),
        ),
      );
    }
    const restoreNode = [...root.querySelectorAll("[data-focus]")].find(
      (n) => n.dataset.focus === restore,
    );
    const focus =
      restoreNode ||
      directChapter ||
      initial ||
      root.querySelector(".wp-shortcuts button,.wp-row button");
    focus?.focus({ preventScroll: true });
    if (scroll !== undefined) root.scrollTop = scroll;
    if (focus && (restoreNode || directChapter))
      focus.scrollIntoView({ block: "nearest", inline: "nearest" });
    return true;
  }
  return show;
}

export function moveBrowse(dx, dy) {
  const from = document.activeElement;
  const bands = [...root.querySelectorAll("[data-band]")];
  const current = from?.closest("[data-band]");
  if (!current) return;
  const center = (n) => {
    const r = n.getBoundingClientRect();
    return r.x + r.width / 2;
  };
  const buttons = (band) => [...band.querySelectorAll("button:not(:disabled)")];
  let target;
  if (dx) {
    const row = buttons(current);
    target = row[row.indexOf(from) + dx];
  } else {
    const next = bands[bands.indexOf(current) + dy];
    if (next) {
      const visible = buttons(next).filter((n) => {
        const r = n.getBoundingClientRect();
        return r.right > 30 && r.left < innerWidth - 30;
      });
      target = visible.sort(
        (a, b) =>
          Math.abs(center(a) - center(from)) -
          Math.abs(center(b) - center(from)),
      )[0];
    }
  }
  if (target) {
    target.focus({ preventScroll: true });
    target.scrollIntoView({ block: "nearest", inline: "nearest" });
    if (dy && target.closest(".wp-episode,.wp-poster,.wp-person,.wp-record")) {
      const section = target.closest(".wp-section");
      const top = section.getBoundingClientRect().top;
      if (top > innerHeight * 0.3 || top < 0)
        root.scrollTop += top - innerHeight * 0.16;
    } else if (target.closest(".wp-nav,.wp-hero")) root.scrollTop = 0;
  }
}
