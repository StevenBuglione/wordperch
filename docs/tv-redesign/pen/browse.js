// Scrollable TV compositions use the same private edition IDs and destinations as Pen.

import { detailRecord, renderDetail } from "./tv-detail.js";

const root = document.querySelector("#browse");
const asset = (name) =>
  name.startsWith("/media/")
    ? name
    : "local-library/assets/" + encodeURIComponent(name) + ".webp";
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
  const art = el("figure", "wp-recordart");
  art.setAttribute("aria-hidden", "true");
  if (record.art) art.append(picture(record.art));
  else if (record.quote)
    art.append(el("blockquote", "", "“" + record.quote + "”"));
  else if (record.nodes?.length) {
    const nodes = record.nodes;
    const tree = record.kind === "Relationship map";
    const parent = nodes.find((n) => nodes.some((c) => c.parent === n.id));
    art.classList.add(tree && parent ? "wp-treeart" : "wp-guideart");
    if (tree && parent) {
      art.append(el("b", "", parent.title));
      const branch = el("section", "wp-branches");
      for (const child of nodes
        .filter((n) => n.parent === parent.id)
        .slice(0, 2))
        branch.append(el("i", "", child.title));
      art.append(branch);
    } else for (const n of nodes.slice(0, 3)) art.append(el("i", "", n.title));
  }
  if (art.childElementCount) b.append(art);
  b.append(
    el("small", "", record.kind),
    el("strong", "", record.title),
    el("span", "", [record.book, record.chapter].filter(Boolean).join(" · ")),
  );
  return b;
}
function position(book, readSaved) {
  const saved = book.edition ? readSaved(book.edition) : {};
  return {
    index: saved.index ?? book.index ?? 0,
    wpm: saved.wpm || book.wpm || 300,
  };
}

export function makeBrowse(
  catalog,
  go,
  onFocus,
  {
    readSaved = () => ({}),
    jumpReader = () => {},
    extraDestinations = [],
    action = () => {},
  } = {},
) {
  const lookup = new Map(catalog.books.map((b) => [b.id, b]));
  const railState = new Map();
  let contentFocus;
  root.addEventListener("focusin", (e) => {
    if (e.target.dataset.focus && !e.target.closest(".wp-drawer")) {
      if (!e.target.closest(".wp-locator"))
        contentFocus = e.target.dataset.focus;
      onFocus(e.target.dataset.focus);
    }
  });
  let drawer, invoker, returnFocus;
  function closeDrawer() {
    if (!drawer?.open) return false;
    drawer.close();
    invoker.setAttribute("aria-expanded", "false");
    (returnFocus?.isConnected ? returnFocus : invoker).focus({
      preventScroll: true,
    });
    return true;
  }
  function openDrawer() {
    if (!drawer?.isConnected || drawer.open) return;
    returnFocus = document.activeElement;
    drawer.showModal();
    invoker.setAttribute("aria-expanded", "true");
    (
      drawer.querySelector("[aria-current]") || drawer.querySelector("button")
    ).focus();
  }
  root.addEventListener("keydown", (e) => {
    if (drawer?.open) {
      const items = [...drawer.querySelectorAll("button")];
      const i = items.indexOf(document.activeElement);
      if (["ArrowDown", "ArrowUp"].includes(e.key)) {
        e.preventDefault();
        e.stopPropagation();
        items[
          Math.max(
            0,
            Math.min(items.length - 1, i + (e.key === "ArrowDown" ? 1 : -1)),
          )
        ].focus();
      } else if (["Escape", "Backspace", "ArrowRight"].includes(e.key)) {
        e.preventDefault();
        e.stopPropagation();
        closeDrawer();
      }
    } else if (
      e.key === "ArrowLeft" &&
      document.activeElement ===
        document.activeElement?.closest("[data-band]")?.querySelector("button")
    ) {
      e.preventDefault();
      e.stopPropagation();
      openDrawer();
    }
  });
  function capture() {
    return {
      focus: document.activeElement?.closest(".wp-locator,.wp-drawer")
        ? contentFocus || "navigation"
        : document.activeElement?.dataset.focus,
      scroll: root.scrollTop,
      shelves: [...root.querySelectorAll(".wp-row")].map((row) => [
        row.getAttribute("aria-label"),
        row.scrollLeft,
      ]),
      query: catalog.query,
      noteInputs: [
        root.querySelector(".wp-note-filters")?.dataset.filter,
        root.querySelector(".wp-note-filters input")?.value,
      ],
    };
  }
  function show(route, restore, episode, scroll, snapshot) {
    if (drawer?.open) drawer.close();
    root.onscroll = null;
    const match = /^(Edition|TV contents) (\d+)(?: \/ \d+)?$/.exec(route);
    const book = match && lookup.get(match[2]);
    const collection =
      /^(Book notes|Book boards|All sections|TV contents) ([0-9]+)$/.exec(
        route,
      );
    const scope = collection && lookup.get(collection[2]);
    const notebook = route === "Notebook" || collection?.[1] === "Book notes";
    const boards = route === "Boards" || collection?.[1] === "Book boards";
    const contents =
      !!scope &&
      (collection[1] === "All sections" || collection[1] === "TV contents") &&
      !!scope.sections?.length;
    const record = detailRecord(catalog, route);
    const scenario = catalog.scenario;
    const utility = [
      "Session",
      "Glasses",
      "Settings",
      "Offline",
      "Connecting",
    ].includes(route);
    const search = route === "Search";
    const home = route === "Home",
      library = route === "Library",
      saved = route === "Saved";
    const detail = !!book && (match[1] === "Edition" || !!book.parts?.length);
    const castMatch = /^Cast (\d+) \/ ([^/]+?)( source)?$/.exec(route);
    const castBook = castMatch && lookup.get(castMatch[1]);
    const person = castBook?.people?.find((p) => p.id === castMatch[2]);
    if (
      !(
        home ||
        library ||
        saved ||
        detail ||
        person ||
        notebook ||
        boards ||
        contents ||
        search ||
        record ||
        utility ||
        scenario
      )
    ) {
      root.hidden = true;
      return false;
    }
    root.hidden = false;
    root.replaceChildren();
    contentFocus = undefined;
    root.scrollTop = 0;
    const place = scenario
      ? scenario.area
      : record
        ? record.kind === "Note"
          ? "Notebook"
          : "Boards"
        : notebook
          ? "Notebook"
          : boards
            ? "Boards"
            : contents || detail || person
              ? "Library"
              : route;
    const nav = band(el("nav", "wp-locator"));
    nav.setAttribute("aria-label", "Main navigation");
    invoker = btn(place, "navigation", openDrawer, "wp-menubutton");
    invoker.setAttribute("aria-label", "Open Wordperch navigation");
    invoker.setAttribute("aria-haspopup", "dialog");
    invoker.setAttribute("aria-expanded", "false");
    invoker.setAttribute("aria-controls", "wp-navigation-drawer");
    nav.append(invoker);
    root.append(nav);
    drawer = el("dialog", "wp-drawer");
    drawer.id = "wp-navigation-drawer";
    drawer.setAttribute("aria-label", "Wordperch navigation");
    drawer.append(el("b", "wp-drawerbrand", "Wordperch"));
    for (const name of [
      "Search",
      "Home",
      "Library",
      "Saved",
      "Notebook",
      "Boards",
      ...extraDestinations,
    ]) {
      const b = btn(
        name,
        "menu-" + name,
        () => {
          closeDrawer();
          if (route !== name) go(name);
        },
        "wp-destination",
      );
      if (name === place) b.setAttribute("aria-current", "page");
      drawer.append(b);
    }
    drawer.oncancel = (e) => {
      e.preventDefault();
      closeDrawer();
    };
    drawer.onclick = (e) => {
      if (e.target === drawer) {
        const r = drawer.getBoundingClientRect();
        if (
          e.clientX < r.left ||
          e.clientX > r.right ||
          e.clientY < r.top ||
          e.clientY > r.bottom
        )
          closeDrawer();
      }
    };
    root.append(drawer);
    const notice = catalog.activity;
    if (notice) {
      const toast = band(el("aside", "wp-activity"));
      toast.setAttribute("role", "status");
      toast.append(
        el(
          "b",
          "",
          notice.stage === "failed"
            ? "Illustration interrupted"
            : notice.stage === "preparing"
              ? "Preparing your illustration"
              : "Creating your illustration",
        ),
      );
      toast.append(
        el("p", "", notice.stage === "failed" ? notice.detail : notice.title),
      );
      toast.append(
        btn(
          notice.stage === "failed" ? "Dismiss" : "Hide",
          "activity-dismiss",
          () => action("activity-dismiss"),
          "wp-secondary",
        ),
      );
      if (notice.stage !== "failed") toast.classList.add("wp-in-progress");
      root.append(toast);
    }
    if (catalog.reply) {
      const reply = band(el("aside", "wp-activity wp-reply"));
      reply.setAttribute("aria-label", "Jeff");
      reply.append(
        el("b", "", "Jeff"),
        el("p", "", catalog.reply),
        btn(
          "Dismiss",
          "reply-dismiss",
          () => action("reply-dismiss"),
          "wp-secondary",
        ),
      );
      root.append(reply);
    }
    root.dataset.route = route;
    root.dataset.surface = home
      ? "home"
      : detail
        ? "edition"
        : person
          ? "portrait"
          : "collection";
    const featured = home
      ? lookup.get(catalog.current) || catalog.books[0]
      : contents
        ? null
        : book;
    function posters(title, books) {
      return rail(
        title,
        books.map((b) => poster(b, go, title)),
      );
    }
    let initial, directChapter;
    if (featured) {
      const pos = position(featured, readSaved);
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
      if (featured.wordCount && pos.index && featured.bookmark !== false)
        meta.push(
          Math.floor((100 * pos.index) / featured.wordCount) + "% read",
        );
      inner.append(el("p", "wp-meta", meta.filter(Boolean).join("　·　")));
      if (active || chapters[0])
        inner.append(el("p", "wp-logline", (active || chapters[0]).teaser));
      const actions = band(el("div", "wp-actions"));
      const progress = active?.section || featured.current;
      const primary = featured.edition
        ? pos.index && progress && featured.bookmark !== false
          ? "Resume " + progress
          : "Read on TV"
        : home
          ? "Book details"
          : "Open book notes";
      initial = btn(
        primary,
        "hero-primary",
        () =>
          go(
            (featured.edition
              ? "TV read "
              : home
                ? "Edition "
                : "Book notes ") + featured.id,
          ),
        "wp-primary",
      );
      if (featured.edition) {
        const play = el("span", "wp-play");
        play.setAttribute("aria-hidden", "true");
        initial.prepend(play);
      }
      actions.append(initial);
      if (home && featured.edition)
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
    if (record || utility || scenario) {
      initial = renderDetail({
        root,
        route,
        record,
        catalog,
        go,
        action,
        button: btn,
        band,
        picture,
      });
    } else if (search) {
      root.append(el("h1", "wp-page-title", "Search"));
      const form = band(el("form", "wp-search wp-actions"));
      const input = el("input");
      input.type = "search";
      input.setAttribute("aria-label", "Title or author");
      input.placeholder = "Title or author";
      input.dataset.focus = "search-input";
      input.value = snapshot?.query ?? catalog.query ?? "";
      const submit = btn(
        "Show results",
        "search-results",
        () => root.querySelector(".wp-poster")?.focus(),
        "wp-primary",
      );
      form.append(input, submit);
      root.append(form);
      function results() {
        catalog.query = input.value;
        root.querySelector(".wp-section")?.remove();
        root.querySelector(".wp-empty")?.remove();
        const q = input.value.trim().toLocaleLowerCase();
        const matches = catalog.books.filter((b) =>
          [b.title, b.author].some((t) =>
            (t || "").toLocaleLowerCase().includes(q),
          ),
        );
        if (matches.length)
          posters(
            q
              ? matches.length + (matches.length === 1 ? " match" : " matches")
              : "Browse by title",
            matches,
          );
        else root.append(el("p", "wp-empty", "No books match this search."));
      }
      input.addEventListener("input", results);
      input.addEventListener("keydown", (event) => {
        if (event.key !== "Enter") return;
        event.preventDefault();
        root.querySelector(".wp-poster")?.focus();
      });
      form.onsubmit = (e) => {
        e.preventDefault();
        root.querySelector(".wp-poster")?.focus();
      };
      results();
      initial = input;
    } else if (notebook || boards) {
      const records = catalog.saved.filter(
        (r) =>
          (r.kind === "Note") === notebook &&
          (!scope ||
            (notebook
              ? r.edition
                ? r.edition === scope.edition
                : r.book === scope.title
              : scope.boards?.includes(r.route.slice(6)))),
      );
      const lead =
        records.find((r) =>
          notebook ? r.title !== "Capture needs review" : r.art,
        ) || records[0];
      if (lead) {
        const hero = el(
          "section",
          "wp-hero wp-bookhero wp-collectionhero" +
            (notebook ? " wp-plainhero" : ""),
        );
        const cover = catalog.books.find(
          (b) => b.title.toLocaleLowerCase() === lead.book?.toLocaleLowerCase(),
        )?.cover;
        if (lead.art || cover) hero.append(picture(lead.art || cover));
        const copy = el("section", "wp-herocopy");
        copy.append(
          el("p", "wp-byline", scope?.title || place),
          el("h1", "", lead.title),
          el(
            "p",
            "wp-meta",
            [lead.book, lead.chapter].filter(Boolean).join("　·　") ||
              lead.kind,
          ),
        );
        const actions = band(el("section", "wp-actions"));
        initial = btn(
          notebook ? "Open note" : "View board",
          "lead-record",
          () => go(lead.route),
          "wp-primary",
        );
        actions.append(initial);
        copy.append(actions);
        hero.append(copy);
        root.append(hero);
      } else
        root.append(el("h1", "wp-page-title", scope ? scope.title : place));
      if (!records.length)
        root.append(
          el(
            "p",
            "wp-empty",
            notebook ? "No notes saved here yet." : "No boards saved here yet.",
          ),
        );
      if (notebook && records.length) {
        const filters = band(
          el("section", "wp-actions wp-shortcuts wp-note-filters"),
        );
        const groups = new Map([
          ["All notes", records],
          [
            "Review",
            records.filter(
              (r) => r.question || r.title === "Capture needs review",
            ),
          ],
        ]);
        for (const record of records) {
          for (const key of [
            record.book && "Book · " + record.book,
            ...(record.ideas || []).map((i) => "Idea · " + i),
          ].filter(Boolean))
            groups.set(key, [...(groups.get(key) || []), record]);
        }
        let selected = groups.has(snapshot?.noteInputs?.[0])
          ? snapshot.noteInputs[0]
          : "All notes";
        const select = btn(
          selected,
          "note-filter",
          () => {
            const dialog = el("dialog", "wp-filter-dialog wp-drawer");
            dialog.setAttribute("aria-label", "Filter notes");
            const close = () => {
              dialog.close();
              dialog.remove();
              select.focus({ preventScroll: true });
            };
            dialog.append(el("b", "wp-drawerbrand", "Filter notes"));
            for (const label of groups.keys()) {
              const item = btn(
                label,
                "filter-" + label,
                () => {
                  selected = label;
                  select.textContent = label;
                  filters.dataset.filter = selected;
                  filterNotes();
                  close();
                },
                "wp-destination",
              );
              if (label === selected) item.setAttribute("aria-current", "true");
              dialog.append(item);
            }
            dialog.oncancel = (event) => {
              event.preventDefault();
              close();
            };
            dialog.onkeydown = (event) => {
              const buttons = [...dialog.querySelectorAll("button")];
              if (event.key === "Escape" || event.key === "ArrowLeft") {
                event.preventDefault();
                event.stopPropagation();
                close();
              }
              if (event.key === "ArrowDown" || event.key === "ArrowUp") {
                event.preventDefault();
                event.stopPropagation();
                const i = buttons.indexOf(document.activeElement);
                buttons[
                  Math.max(
                    0,
                    Math.min(
                      buttons.length - 1,
                      i + (event.key === "ArrowDown" ? 1 : -1),
                    ),
                  )
                ].focus();
              }
            };
            root.append(dialog);
            dialog.showModal();
            dialog.querySelector("[aria-current]")?.focus();
          },
          "wp-secondary",
        );
        select.setAttribute("aria-haspopup", "dialog");
        filters.dataset.filter = selected;
        const input = el("input");
        input.type = "search";
        input.placeholder = "Search notes";
        input.setAttribute("aria-label", "Search notes");
        select.dataset.focus = "note-filter";
        input.dataset.focus = "note-search";
        filters.append(select, input);
        root.append(filters);
        const filterNotes = () => {
          root.querySelector(".wp-section")?.remove();
          root.querySelector(".wp-empty-results")?.remove();
          const q = input.value.trim().toLocaleLowerCase();
          const matches = groups
            .get(selected)
            .filter((r) =>
              [
                r.title,
                r.book,
                r.chapter,
                r.quote,
                r.body,
                ...(r.ideas || []),
              ].some((t) => (t || "").toLocaleLowerCase().includes(q)),
            );
          if (matches.length)
            rail(
              "Reading notes",
              matches.map((r) => savedItem(r, go)),
            );
          else
            root.append(
              el("p", "wp-empty wp-empty-results", "No matching notes."),
            );
        };

        if (snapshot?.noteInputs?.[1]) input.value = snapshot.noteInputs[1];

        input.oninput = filterNotes;
        input.onkeydown = (e) => {
          if (e.key === "Enter") {
            e.preventDefault();
            root.querySelector(".wp-record")?.focus();
          }
        };
        filterNotes();
      } else
        for (const kind of new Set(records.map((r) => r.kind))) {
          const heading =
            {
              Illustration: "Illustrations",
              "Chapter recap": "Chapter recaps",
              "Relationship map": "Relationships",
              Guide: "Guides",
            }[kind] || kind;
          rail(
            heading,
            records.filter((r) => r.kind === kind).map((r) => savedItem(r, go)),
          );
        }
    } else if (contents) {
      const head = el("header", "wp-contents-head");
      head.append(el("p", "wp-byline", scope.title), el("h1", "", "Contents"));
      const controls = band(el("section", "wp-actions"));
      const pos = position(scope, readSaved);
      const chapters = scope.sections;
      const current =
        chapters.findLast((c) => c.start <= pos.index) || chapters[0];
      const jump = btn(
        "Current chapter",
        "toc-current",
        () => {
          const target = root.querySelector(
            '[data-focus="toc-' + current.start + '"]',
          );
          target?.focus({ preventScroll: true });
          if (target) reveal(target);
        },
        "wp-primary",
      );
      controls.append(jump);
      head.append(controls);
      root.append(head);
      const parts = new Map();
      const illustrated = new Map(
        (scope.parts || []).flatMap((part) =>
          part.chapters.map((chapter) => [
            chapter.start,
            { part: part.name, ...chapter },
          ]),
        ),
      );
      let group = "Chapters";
      for (const chapter of chapters) {
        if (illustrated.has(chapter.start))
          group = illustrated.get(chapter.start).part;
        const label = chapter.frontMatter ? "Front and back matter" : group;
        if (!parts.has(label)) parts.set(label, []);
        parts.get(label).push(chapter);
      }
      for (const [label, rows] of [...parts].sort(
        ([a], [b]) =>
          Number(a === "Front and back matter") -
          Number(b === "Front and back matter"),
      )) {
        const list = band(el("section", "wp-contents"));
        list.setAttribute("aria-label", label);
        list.append(el("h2", "", label));
        for (const chapter of rows) {
          const card = illustrated.get(chapter.start);
          const row = btn("", "toc-" + chapter.start, () => {
            jumpReader(chapter === current ? pos.index : chapter.start);
            go("TV read " + scope.id);
          });
          if (card?.asset) row.append(picture(card.asset));
          const label = el("strong", "", chapter.title);
          if (card && card.title !== chapter.title)
            label.append(el("small", "", card.title));
          row.append(label);
          if (chapter === current) {
            row.setAttribute("aria-current", "location");
            row.append(el("small", "wp-current-chapter", "Current chapter"));
          }
          list.append(row);
        }
        root.append(list);
      }
      initial = jump;
    } else if (person) {
      const article = el("article", "wp-profile");
      const img = picture(person.image);
      img.loading = "eager";
      article.append(img);
      const info = el("section", "wp-profilecopy");
      const sourced = !!castMatch[3];
      info.append(
        el("p", "wp-byline", castBook.title + "　/　Cast"),
        el("h1", "", person.name),
        el("p", "wp-profile-role", person.role),
      );
      if (sourced) {
        for (const passage of person.evidence || [])
          info.append(el("blockquote", "", "“" + passage + "”"));
      } else info.append(el("p", "wp-biography", person.bio));
      const actions = band(el("section", "wp-actions"));
      initial = btn(
        sourced ? "Back to portrait" : "Source passage",
        "source",
        () => go(sourced ? "Back" : route + " source"),
        "wp-primary",
      );
      actions.append(
        initial,
        btn("Back", "back", () => go("Back"), "wp-secondary"),
      );
      info.append(actions);
      article.append(info);
      root.append(article);
    } else if (home) {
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
      if (!fiction.length) posters("Your library", catalog.books);
      else posters("Fiction in your library", fiction);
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
      const contents = book.parts || [];
      const parts = contents.length
        ? contents
        : book.sections?.length
          ? [
              {
                name: "",
                chapters: book.sections
                  .filter((s) => !s.frontMatter)
                  .slice(0, 12)
                  .map((s) => ({
                    title: s.title,
                    section: "",
                    start: s.start,
                    end:
                      s.end ||
                      book.sections.find((c) => c.start > s.start)?.start ||
                      book.wordCount,
                  })),
              },
            ].filter((p) => p.chapters.length)
          : [];
      if (parts.length) {
        const pos = position(book, readSaved);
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
            const art = el(
              "span",
              "wp-episodeart" + (c.asset ? "" : " wp-episodeplain"),
            );
            if (!c.asset && book.cover) art.append(picture(book.cover));
            if (!c.asset) art.append(el("b", "", c.title));
            if (c.asset) art.append(picture(c.asset));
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
                (c.section ? c.section + "   ·   " : "") +
                  minutes +
                  (isCurrent ? " min left" : " min"),
              ),
              c.asset ? el("strong", "", c.title) : el("span"),
              el("span", "wp-teaser", c.teaser || ""),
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
        if (parts.length > 1) chapterBar.append(tabs);
        draw();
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
    if (snapshot?.shelves) {
      const positions = new Map(snapshot.shelves);
      for (const row of root.querySelectorAll(".wp-row"))
        row.scrollLeft = positions.get(row.getAttribute("aria-label")) ?? 0;
    }
    if (!focus) invoker.focus({ preventScroll: true });
    if (focus && (restoreNode || directChapter)) reveal(focus);
    return true;
  }
  show.openDrawer = openDrawer;
  show.closeDrawer = () => {
    const filter = root.querySelector(".wp-filter-dialog[open]");
    if (filter) {
      filter.dispatchEvent(new Event("cancel", { cancelable: true }));
      return true;
    }
    return closeDrawer();
  };
  show.capture = capture;
  show.update = (book) => lookup.set(book.id, book);
  return show;
}

function reveal(target) {
  const row = target.closest(".wp-row");
  const bounds = target.getBoundingClientRect();
  if (row) {
    const rowBounds = row.getBoundingClientRect();
    const margin = Math.min(80, rowBounds.width * 0.045);
    if (bounds.left < rowBounds.left + margin)
      row.scrollLeft += bounds.left - rowBounds.left - margin;
    else if (bounds.right > rowBounds.right - margin)
      row.scrollLeft += bounds.right - rowBounds.right + margin;
  }
  const page = root.getBoundingClientRect();
  const navigation = root.querySelector(".wp-menubutton");
  const top = navigation
    ? navigation.getBoundingClientRect().bottom + 12
    : page.top + 12;
  const bottom = page.bottom - 24;
  if (target.closest(".wp-locator")) return;
  if (bounds.top < top) root.scrollTop += bounds.top - top;
  else if (bounds.bottom > bottom)
    root.scrollTop += Math.min(bounds.bottom - bottom, bounds.top - top);
}

export function moveBrowse(dx, dy) {
  const from = document.activeElement;
  const bands = [...root.querySelectorAll("[data-band]")];
  const current = from?.closest("[data-band]");
  if (dy && from?.classList.contains("wp-detail-text")) {
    const at = from.scrollTop;
    from.scrollTop += dy * from.clientHeight * 0.8;
    if (from.scrollTop !== at) return;
  }
  if (!current) return;
  if (from.closest(".wp-contents") && dy) {
    const buttons = [...current.querySelectorAll("button")];
    const next = buttons[buttons.indexOf(from) + dy];
    if (next) {
      next.focus({ preventScroll: true });
      reveal(next);
      return;
    }
  }
  const center = (n) => {
    const r = n.getBoundingClientRect();
    return r.x + r.width / 2;
  };
  const buttons = (band) => [
    ...band.querySelectorAll(
      'button:not(:disabled),input,select,[tabindex="0"]',
    ),
    ...(band.matches('[tabindex="0"]') ? [band] : []),
  ];
  let target;
  if (dx) {
    const row = buttons(current);
    const index = row.indexOf(from);
    target = row[index + dx];
    if (!target && dx < 0 && !from.closest(".wp-locator")) {
      root.querySelector(".wp-menubutton")?.focus({ preventScroll: true });
      return;
    }
  } else {
    const next = bands[bands.indexOf(current) + dy];
    if (next?.classList.contains("wp-contents")) {
      const rows = buttons(next);
      target = dy > 0 ? rows[0] : rows.at(-1);
    } else if (next) {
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
    reveal(target);
  }
}
