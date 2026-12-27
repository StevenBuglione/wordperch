// Works around Flutter 3.50.3. See "Typing with a screen reader on" in docs/contributing/flutter-client.md.
// With a screen reader's tree on, the browser focuses a field before Flutter listens to it, and Flutter
// then writes the field's old text back over what was typed. Until Flutter listens, it can't have the
// typed text, so that write is refused and Flutter is told what the field holds.
// A program can also fill a field and move on, or press a button, before Flutter listens. Flutter never opens
// that field, so its text is handed to the app at that moment, for the field at the same place only.
// The text may be a password: what is typed goes to that field and nowhere else. Only the text Flutter has is
// remembered, in memory, to recognise its write, and it is dropped when the watch ends. Nothing is stored or logged.
(() => {
  const longest = 3000, listening = new WeakMap(), target = EventTarget.prototype;
  let watched = null, taken = () => {}, give = () => {}, end = () => {};

  function follow(field) {
    if (listening.has(field)) return;
    listening.set(field, 0);
    field.addEventListener = (type, ...rest) => {
      target.addEventListener.call(field, type, ...rest);
      if (type !== 'input') return;
      listening.set(field, listening.get(field) + 1);
      if (field === watched?.field) taken();
    };
    field.removeEventListener = (type, ...rest) => {
      target.removeEventListener.call(field, type, ...rest);
      if (type === 'input') listening.set(field, Math.max(0, listening.get(field) - 1));
    };
  }

  function watch(field) {
    const kind = Object.getPrototypeOf(field), own = Object.getOwnPropertyDescriptor(kind, 'value');
    const held = () => own.get.call(field), events = ['input', 'compositionstart', 'compositionend'];
    let before = held(), typed = false, composing = false, refused = false, ready = false;
    const mine = watched = {field};
    const finish = () => {
      if (mine !== watched) return;
      end();
      if (typed && document.activeElement === field) field.dispatchEvent(new Event('input', {bubbles: true}));
    };
    const heard = event => {
      if (event.type === 'input') typed = true;
      else composing = event.type === 'compositionstart';
      if (ready) setTimeout(finish);
    };
    for (const name of events) target.addEventListener.call(field, name, heard, true);
    Object.defineProperty(field, 'value', {
      configurable: true,
      get: held,
      set(text) {
        refused = typed && text === before && held() !== before;
        if (!refused) own.set.call(field, text);
      },
    });
    field.setSelectionRange = (...range) => {
      if (!refused) kind.setSelectionRange.apply(field, range);
      refused = false;
    };
    const timer = setTimeout(() => end(), longest);
    give = () => {
      const text = held();
      if (!typed || ready || text === before) return;
      const {left, top, width, height} = field.getBoundingClientRect();
      if (window.wordperchTyped?.(left + width / 2, top + height / 2, before, text, field.type === 'password')) before = text;
    };
    taken = () => {
      ready = true;
      if (!composing) queueMicrotask(finish);
    };
    end = () => {
      watched = null;
      before = '';
      taken = give = end = () => {};
      clearTimeout(timer);
      for (const name of events) target.removeEventListener.call(field, name, heard, true);
      delete field.value;
      delete field.setSelectionRange;
    };
  }

  addEventListener('focusin', event => {
    const field = event.composedPath()[0];
    if (field === watched?.field) return;
    end();
    if (field?.dataset?.semanticsRole !== 'text-field') return;
    follow(field);
    if (!listening.get(field)) watch(field);
  }, true);
  addEventListener('focusout', event => {
    const left = watched;
    if (event.composedPath()[0] !== left?.field) return;
    give();
    setTimeout(() => { if (left === watched && document.activeElement !== left.field) end(); });
  }, true);
  for (const press of ['pointerdown', 'click']) {
    addEventListener(press, event => { if (event.composedPath()[0] !== watched?.field) give(); }, true);
  }
})();

// Works around Flutter 3.50.3. See "Turning the screen while writing" in docs/contributing/flutter-client.md.
// With a screen reader's tree on, Flutter puts the tree in a new order when the window changes its size. The browser
// takes the focus from a field that is moved, and what is typed next goes nowhere. Where the browser can move an
// element and leave its focus alone, the field is moved that way. Safari can't yet. It drops the focus without telling
// Flutter, so for a moment after a new size the field gets it back.
(() => {
  const isField = element => element?.dataset?.semanticsRole === 'text-field';

  if (typeof Element.prototype.moveBefore === 'function') {
    const moves = (parent, moved) => {
      const now = document.activeElement;
      return isField(now) && parent.isConnected && moved?.isConnected && moved.contains(now);
    };
    const {insertBefore} = Node.prototype, {append} = Element.prototype;
    Node.prototype.insertBefore = function (moved, before) {
      if (!moves(this, moved)) return insertBefore.call(this, moved, before);
      this.moveBefore(moved, before);
      return moved;
    };
    Element.prototype.append = function (...added) {
      if (added.length === 1 && moves(this, added[0])) this.moveBefore(added[0], null);
      else append.apply(this, added);
    };
    return;
  }

  const settling = 1500, leaving = new Set(['Tab', 'Escape', 'Enter']);
  let field = null, until = 0;

  function keep() {
    const now = document.activeElement;
    if (performance.now() > until || !field?.isConnected || (now !== field && now !== document.body)) field = null;
    if (!field) return;
    if (now !== field) field.focus({preventScroll: true});
    requestAnimationFrame(keep);
  }

  addEventListener('resize', () => {
    until = performance.now() + settling;
    if (field || !isField(document.activeElement)) return;
    field = document.activeElement;
    requestAnimationFrame(keep);
  }, true);
  addEventListener('pointerdown', () => { field = null; }, true);
  addEventListener('keydown', event => { if (leaving.has(event.key)) field = null; }, true);
})();
