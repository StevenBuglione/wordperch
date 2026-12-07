// Shared TV detail screens. Hosts provide data and perform device or gateway actions.
const text = (tag, value, className = "") => {
  const item = document.createElement(tag);
  item.className = className;
  item.textContent = value;
  return item;
};
const sourceLabel = (item) =>
  [item.book, item.chapter].filter(Boolean).join(" · ");
export function recordBook(catalog, record) {
  const exact = catalog.books.find((book) => record.bookId && book.id === String(record.bookId));
  if (exact) return exact;
  const edition = catalog.books.filter((book) => record.edition && book.edition === record.edition);
  if (edition.length === 1) return edition[0];
  const normalize = (value = "") => {
    const plain = value.normalize("NFKC").replace(/^[\s◑◔◕⭘◯●○]+/, "").trim().toLowerCase();
    const at = plain.lastIndexOf(" - ");
    if (at < 0) return plain;
    const left = plain.slice(0, at);
    const right = plain.slice(at + 3);
    return left === right || [":", " (", ","].some(suffix => left.startsWith(right + suffix)) ? left : plain;
  };
  const title = record.book && catalog.books.filter((book) => normalize(book.title) === normalize(record.book));
  return title?.length === 1 ? title[0] : undefined;
}
export function detailRecord(catalog, route) {
  const saved = catalog.activeBoard
    ? [catalog.activeBoard, ...catalog.saved]
    : catalog.saved;
  return saved.find(
    (item) => route === item.route || route.startsWith(item.route + " "),
  );
}
function drawRelationshipLines(map, nodes, buttons) {
  const canvas = document.createElement("canvas");
  canvas.setAttribute("aria-hidden", "true");
  map.prepend(canvas);
  return () => {
    const bounds = map.getBoundingClientRect();
    const scale = window.devicePixelRatio || 1;
    canvas.width = Math.round(bounds.width * scale);
    canvas.height = Math.round(bounds.height * scale);
    const lines = canvas.getContext("2d");
    if (!lines) return;
    lines.scale(scale, scale);
    lines.strokeStyle = "#8c806f";
    lines.lineWidth = 1.5;
    for (const entry of nodes) {
      const parent = buttons.get(entry.parent);
      if (!parent) continue;
      const top = parent.getBoundingClientRect();
      const bottom = buttons.get(entry.id).getBoundingClientRect();
      const x1 = top.left + top.width / 2 - bounds.left;
      const x2 = bottom.left + bottom.width / 2 - bounds.left;
      const y1 = top.bottom - bounds.top;
      const y2 = bottom.top - bounds.top;
      const middle = (y1 + y2) / 2;
      lines.beginPath();
      lines.moveTo(x1, y1);
      lines.lineTo(x1, middle);
      lines.lineTo(x2, middle);
      lines.lineTo(x2, y2);
      lines.stroke();
    }
  };
}
export function renderDetail({
  root,
  route,
  record,
  catalog,
  go,
  action,
  button,
  band,
  picture,
}) {
  const page = text("article", "", "wp-detail");
  const head = text("header", "", "wp-detail-head");
  const controls = band(text("nav", "", "wp-actions wp-detail-actions"));
  controls.setAttribute("aria-label", "Page actions");
  let primary;
  let drawMap;
  const add = (name, key, callback) => {
    const target = button(
      name,
      key,
      callback,
      primary ? "wp-secondary" : "wp-primary",
    );
    controls.append(target);
    primary ??= target;
    return target;
  };
  const title = (kind, name, meta) => {
    head.append(text("p", kind, "wp-byline"), text("h1", name));
    if (meta) head.append(text("p", meta, "wp-detail-meta"));
    page.append(head);
  };
  const body = (value, quote = false) => {
    const block = text(
      quote ? "blockquote" : "section",
      value,
      "wp-detail-text",
    );
    if (value.length > 230) {
      block.tabIndex = 0;
      block.dataset.focus = "detail-text";
      band(block);
      block.setAttribute(
        "aria-label",
        quote ? "Source passage" : "Reading text",
      );
    }
    page.append(block);
  };
  const back = () => add("Back", "detail-back", () => go("Back"));

  if (record?.kind === "Note") {
    const source = route.endsWith(" source");
    const book = recordBook(catalog, record);
    title(
      source ? "Source passage" : "Notebook",
      record.title,
      sourceLabel(record),
    );
    if (book?.cover) {
      const cover = picture(book.cover);
      cover.className = "wp-detail-cover";
      head.append(cover);
      page.classList.add("wp-note-detail");
    }
    if (record.edition && book?.edition && record.edition !== book.edition)
      page.append(
        text("p", "Saved with a different edition", "wp-detail-status"),
      );
    body(
      source
        ? record.quote
        : record.body?.trim() && record.body.trim() !== "[BLANK_AUDIO]"
          ? record.body
          : "No speech was transcribed. The source passage is saved with this capture.",
      source,
    );
    if (!source && record.quote)
      add("Read passage", "note-source", () => go(record.route + " source"));
    if (book && !source)
      add("Book notes", "note-book", () => go("Book notes " + book.id));
    if (source)
      add("Back to note", "note-source-back", () =>
        action("note-back", record.route),
      );
    else back();
  } else if (record) {
    const image =
      record.art && (record.type === "image" || record.kind === "Illustration");
    const tail = route.slice(record.route.length);
    const full = tail === " full";
    const request = tail === " request";
    const source =
      / source(?: \/ \d+)?$/.test(tail) ||
      (catalog.activeBoard?.route === record.route && catalog.boardSource);
    const nodes = record.nodes || [];
    const index = Math.min(
      Math.max(
        0,
        catalog.activeBoard?.route === record.route && catalog.boardStep != null
          ? catalog.boardStep
          : Number(/ (?:event|step|person) (\d+)/.exec(tail)?.[1] || 1) - 1,
      ),
      Math.max(0, nodes.length - 1),
    );
    const current = nodes[index];
    const pick = (i) => {
      if (catalog.activeBoard?.route === record.route) action("board-step", i);
      else go(record.route + " event " + (i + 1));
    };
    if (image && !request) {
      const art = picture(record.art);
      art.alt = record.title;
      page.classList.add(full ? "wp-image-full" : "wp-image-detail");
      page.append(art);
    }
    if (!full)
      title(
        request ? "Image request" : record.kind,
        record.title,
        sourceLabel(record) || record.subtitle,
      );
    if (image) {
      if (request)
        body(
          current?.body || record.subtitle || "Illustration created with Jeff.",
        );
      else if (!full) {
        add("Fullscreen", "board-full", () => go(record.route + " full"));
        if (current?.body)
          add("View request", "board-request", () =>
            go(record.route + " request"),
          );
      }
    } else if (current) {
      const relationships =
        record.type === "tree" ||
        record.type === "characters" ||
        record.kind === "Relationship map";
      if (!source && (relationships || nodes.length > 1)) {
        const steps = text("nav", "", "wp-record-steps");
        steps.setAttribute(
          "aria-label",
          relationships ? "People and relationships" : "Board steps",
        );
        const linked = relationships && nodes.some((entry) => entry.parent);
        const levels = new Map();
        const rows = [];
        const buttons = new Map();
        if (linked) steps.classList.add("wp-relationship-map");
        else band(steps);
        nodes.forEach((entry, i) => {
          const parent =
            relationships && nodes.find((person) => person.id === entry.parent);
          const target = button(
            entry.title,
            "board-step-" + i,
            () => pick(i),
            "wp-secondary",
          );
          target.setAttribute("aria-pressed", String(i === index));
          if (parent)
            target.append(
              text(
                "small",
                [entry.relationship, parent.title].filter(Boolean).join(" · "),
              ),
            );
          if (linked) {
            const level = parent ? (levels.get(parent.id) ?? -1) + 1 : 0;
            levels.set(entry.id, level);
            if (!rows[level]) rows[level] = band(text("div", "", "wp-map-row"));
            rows[level].append(target);
            buttons.set(entry.id, target);
          } else steps.append(target);
          if (relationships && i === index) primary = target;
        });
        if (linked) {
          steps.append(...rows.filter(Boolean));
          drawMap = drawRelationshipLines(steps, nodes, buttons);
        }
        page.append(steps);
      }
      if (!relationships)
        page.append(
          text(
            "p",
            `Step ${index + 1} of ${nodes.length}`,
            "wp-byline wp-step-count",
          ),
        );
      const stepTitle = text("h2", source ? "Source passage" : current.title);
      stepTitle.setAttribute("aria-live", "polite");
      page.append(stepTitle);
      body(source ? current.quote : current.body, source);
      if (source)
        add("Back to board", "board-source-back", () =>
          catalog.boardSource ? action("board-source") : go("Back"),
        );
      else {
        if (!relationships && index + 1 < nodes.length)
          add("Next step", "board-next", () => pick(index + 1));
        if (!relationships && index > 0)
          add("Previous step", "board-prev", () => pick(index - 1));
        if (current.quote)
          add("View passage", "board-source", () =>
            catalog.activeBoard?.route === record.route
              ? action("board-source")
              : go(route + " source"),
          );
        if (
          catalog.activeBoard?.route === record.route &&
          record.type === "recap"
        )
          add("Pause Jeff", "board-pause", () => action("board-pause"));
      }
    }
    if (!full && catalog.activeBoard?.route === record.route) {
      if (!catalog.boardSaved)
        add(catalog.boardSaving ? "Saving…" : "Save board", "board-save", () =>
          action("board-save"),
        );
    }
    if (!source) back();
  } else if (catalog.scenario) {
    const scenario = catalog.scenario;
    title(scenario.area, scenario.title, scenario.meta);
    if (scenario.question) controls.classList.add("wp-quiz-answers");
    for (const item of scenario.copy) body(item, item.startsWith("“"));
    for (const choice of scenario.actions)
      add(choice.label, "scenario-" + choice.index, () =>
        action("scenario", choice.go),
      );
    if (!primary) back();
  } else {
    const utility = {
      Session: [
        "Reading session",
        "Ready for a chapter recap",
        "On your glasses, choose Chapter recap on TV or ask Jeff to walk through what you’ve read.",
      ],
      Glasses: [
        "Even G2",
        "Talk to Jeff",
        "Open Wordperch on your glasses. Ask “Show my notebook on the TV” or “Walk through what I just read.”",
      ],
      Settings: [
        "Settings",
        "Library connection",
        catalog.connection?.connected ? "Connected to Wordperch" : "Use the same gateway as Wordperch on your phone and glasses.",
      ],
      Connecting: [
        "Library",
        "Connecting to Wordperch",
        "Loading your library and reading position.",
      ],
      Offline: [
        "Library",
        "Library unavailable",
        catalog.connection?.error ||
          "Reconnect to your Wordperch gateway to browse and read.",
      ],
    }[route];
    title(...utility);
    if (route === "Session")
      add("Talk to Jeff on G2", "session-guide", () => go("Glasses"));
    if (route === "Offline") {
      add("Retry connection", "network-retry", () => action("connect-retry"));
      add("Settings", "network-settings", () => go("Settings"));
      if (catalog.saved.some((item) => item.kind === "Note"))
        add("Open notebook", "cached-notes", () => go("Notebook"));
    }
    if (route === "Settings") {
      const help = text("p", "To talk with Jeff, start on your G2. Say “Talk through this with me on the TV.”", "wp-detail-meta");
      page.append(help);
      const form = band(text("form", "", "wp-connection-form"));
      form.onsubmit = (event) => event.preventDefault();
      const field = (name, type, value) => {
        const label = text("label", name);
        const input = document.createElement("input");
        input.type = type;
        input.value = value || "";
        input.dataset.focus = name;
        input.autocomplete = "off";
        label.append(input);
        form.append(label);
        return input;
      };
      const address = field(
        "Gateway address",
        "url",
        catalog.connection?.address,
      );
      const key = field("Access key", "password");
      if (catalog.connection?.error)
        form.append(text("p", catalog.connection.error, "wp-detail-status"));
      const connect = button("Connect", "connect", () =>
        action("connect", { address: address.value, key: key.value }), "wp-primary");
      form.append(connect);
      form.append(button("Pair with WordPerch 2.0", "connect-v2", () =>
        action("pair-v2-display", { address: address.value })));

      page.append(form);
      form.hidden = Boolean(catalog.connection?.connected && !catalog.connection?.error);
      if (form.hidden) {
        add("Change connection", "connection-edit", () => {
          form.hidden = false;
          address.focus();
        });
      } else primary = address;
    }
    back();
  }
  page.append(controls);
  root.append(page);
  if (drawMap) {
    const observer = new ResizeObserver(() => {
      if (page.isConnected) drawMap();
      else observer.disconnect();
    });
    observer.observe(page.querySelector(".wp-relationship-map"));
  }
  return primary;
}
