// The paired TV presents validated state. Voice and storage are owned by the phone and gateway.
const phases = {
  connecting: "Connecting",
  listening: "Listening",
  thinking: "Thinking",
  answer: "Ready for a follow-up",
  speaking: "Speaking",
  "audio-unavailable": "Audio unavailable",
};
export function createLiveView(root, act) {
  const surface = document.createElement("dialog");
  surface.className = "wp-live";
  surface.setAttribute("aria-label", "Live conversation");
  surface.innerHTML = `
    <header><p class="wp-live-context"></p><p class="wp-live-name"></p></header>
    <main class="wp-live-stage">
      <span class="wp-live-orb" aria-hidden="true"></span>
      <section class="wp-live-turn">
        <p class="wp-live-phase" role="status"></p>
        <p class="wp-live-caption"></p>
        <section class="wp-live-card" hidden><h2></h2><p class="wp-live-body"></p></section>
        <section class="wp-live-visual" hidden aria-label="Reading explanation"></section>
        <blockquote class="wp-live-source" hidden tabindex="0"></blockquote>
        <p class="wp-live-receipt" role="status"></p>
        <p class="wp-live-activity" role="status" hidden></p>
        <section class="wp-live-history" hidden tabindex="0" aria-label="Conversation history"></section>
      </section>
    </main>
    <footer>
      <button type="button" data-action="save">Save note</button>
      <button type="button" data-action="undo">Undo save</button>
      <button type="button" data-action="source">Read passage</button>
      <button type="button" data-action="history">History</button>
      <button type="button" data-action="open-visual" hidden>Open illustration</button>
      <button type="button" data-action="dismiss">Close</button>
    </footer>`;
  root.append(surface);
  const find = selector => surface.querySelector(selector);
  const write = (selector, value) => {
    const target = find(selector);
    if (target.textContent !== value) target.textContent = value;
  };
  const buttons = [...surface.querySelectorAll("button")];
  const controls = Object.fromEntries(buttons.map(button => [button.dataset.action, button]));
  let active, suspended, source = false, history = false, pending = false, closed, visualKey = "", selected;

  function close() {
    if (!surface.open) return;
    const before = suspended;
    suspended = undefined;
    surface.close();
    if (before?.isConnected) before.focus({ preventScroll: true });
  }
  function update(state) {
    const fresh = active?.id !== state?.id;
    active = state;
    if (!state?.open || closed === state.id) return close();
    if (fresh) {
      source = history = false;
      pending = false;
    }
    surface.dataset.stage = state.stage;
    surface.classList.toggle("has-result", Boolean(state.caption || state.draft));
    write(".wp-live-name", (state.name || "Jeff") + " Live");
    write(".wp-live-context", [state.book, state.chapter].filter(Boolean).join(" · "));
    write(".wp-live-phase", phases[state.stage] || phases.thinking);
    write(".wp-live-caption", state.caption || "");
    const draft = state.draft;
    find(".wp-live-card").hidden = !draft;
    write(".wp-live-card h2", draft?.headline || "");
    write(".wp-live-body", draft?.body || "");
    write(".wp-live-receipt", draft?.receipt || "");
    const activity = state.activity;
    find(".wp-live-activity").hidden = !activity;
    write(".wp-live-activity", activity ? (activity.stage === "failed" ? activity.title : `Creating ${activity.title || "your illustration"}…`) : "");
    controls["open-visual"].hidden = !state.availableVisual;
    controls["open-visual"].textContent = state.availableVisual === "characters" ? "Explore characters" : "Open illustration";
    const visual = find(".wp-live-visual");
    const key = JSON.stringify(state.visual);
    if (key !== visualKey) {
      visualKey = key;
      selected = undefined;
      const parts = state.visual?.sections || [];
      visual.replaceChildren(...parts.map((part, i) => {
        const item = document.createElement("button");
        item.type = "button";
        item.dataset.section = String(i);
        item.textContent = part.label + "\n" + part.body;
        item.onclick = () => { selected = part; source = true; update(active); };
        return item;
      }));
      visual.dataset.layout = state.visual?.layout || "";
    }
    visual.hidden = !state.visual || Boolean(draft);
    const passage = (draft ? state.source : selected?.evidence || state.evidence || state.source) || "";
    write(".wp-live-source", passage);
    const sourceAvailable = Boolean(passage);
    find(".wp-live-source").hidden = !source || !sourceAvailable;
    controls.source.textContent = source ? "Hide passage" : "Read passage";
    controls.source.hidden = !sourceAvailable;
    controls.save.hidden = draft?.state !== "draft";
    controls.undo.hidden = draft?.state !== "saved";
    controls.save.disabled = controls.undo.disabled = pending;
    const entries = (state.history || []).map(turn => turn.question + "\n" + turn.reply).join("\n\n");
    write(".wp-live-history", entries);
    find(".wp-live-history").hidden = !history || !entries;
    controls.history.hidden = !entries;
    controls.history.textContent = history ? "Close history" : "History";
    const focused = document.activeElement;
    if (!surface.open) {
      suspended = focused;
      surface.showModal();
      controls.dismiss.focus({ preventScroll: true });
    } else if (surface.contains(focused) && (focused.hidden || focused.disabled)) {
      const replacement = focused === controls.save ? controls.undo : focused === controls.undo ? controls.save : controls.dismiss;
      (replacement.hidden || replacement.disabled ? controls.dismiss : replacement).focus({ preventScroll: true });
    }
  }

  async function click(action) {
    if (!active) return;
    if (action === "source" || action === "history") {
      if (action === "source") source = !source;
      if (action === "history") history = !history;
      update(active);
      return;
    }
    if (action === "dismiss") {
      closed = active.id;
      close();
      await act({ action, id: active.id, version: active.draftVersion });
      return;
    }
    if (pending) return;
    pending = true;
    const current = active;
    try { await act({ action, id: current.id, version: current.draftVersion }); }
    finally { pending = false; }
  }

  for (const button of buttons) button.onclick = () => void click(button.dataset.action);
  surface.oncancel = event => { event.preventDefault(); void click("dismiss"); };
  surface.onkeydown = event => {
    event.stopPropagation();
    const { key } = event;
    if (key === "Escape" || key === "Backspace" || key === "BrowserBack") {
      event.preventDefault();
      void click("dismiss");
      return;
    }
    if (!["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight"].includes(key)) return;
    event.preventDefault();
    const items = [...surface.querySelectorAll("button")].filter(item => !item.hidden && !item.disabled && item.getClientRects().length);
    const focused = document.activeElement;
    const detail = [".wp-live-history", ".wp-live-source"].map(find).find(item => !item.hidden);
    if (key === "ArrowUp" && !detail && !find(".wp-live-visual").hidden) { find(".wp-live-visual button")?.focus(); return; }
    if (key === "ArrowUp" && detail) {
      if (focused === detail) detail.scrollTop -= detail.clientHeight * 0.85;
      else detail.focus();
      return;
    }
    if (key === "ArrowDown" && focused === detail && detail.scrollTop + detail.clientHeight < detail.scrollHeight) {
      detail.scrollTop += detail.clientHeight * 0.85;
      return;
    }
    const direction = key === "ArrowLeft" ? -1 : 1;
    items[Math.max(0, Math.min(items.length - 1, items.indexOf(focused) + direction))]?.focus();
  };
  return { update, back() { if (!surface.open) return false; void click("dismiss"); return true; } };
}
