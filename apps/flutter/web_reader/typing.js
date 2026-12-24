// With a screen reader's tree on, the browser focuses a field before Flutter takes it over.
// Flutter then writes the field's old text back, which erased the first letters typed.
// Until it has caught up, keep what was typed and hand it over again.
(() => {
  const settling = 3000, again = [50, 150, 300, 600, 1000, 1500, 2000, 2900];
  let watched = null, end = () => {};
  function watch(field) {
    watched = field;
    const start = field.value, own = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(field), 'value');
    let typed = false, composing = false, kept = false;
    const hand = () => {
      if (typed && !composing && document.activeElement === field) field.dispatchEvent(new Event('input', {bubbles: true}));
    };
    const heard = event => {
      if (event.type === 'input') typed ||= event.isTrusted || own.get.call(field) !== start;
      else composing = event.type !== 'compositionend';
    };
    const events = ['input', 'compositionstart', 'compositionend'];
    for (const name of events) field.addEventListener(name, heard, true);
    Object.defineProperty(field, 'value', {
      configurable: true,
      get() { return own.get.call(field); },
      set(text) {
        kept = typed && text === start && own.get.call(field) !== start;
        if (kept) queueMicrotask(hand); else own.set.call(field, text);
      },
    });
    field.setSelectionRange = (...range) => {
      if (!kept) Object.getPrototypeOf(field).setSelectionRange.apply(field, range);
      kept = false;
    };
    const timers = [...again.map(wait => setTimeout(hand, wait)), setTimeout(() => end(), settling)];
    end = () => {
      end = () => {};
      watched = null;
      timers.forEach(clearTimeout);
      for (const name of events) field.removeEventListener(name, heard, true);
      delete field.value;
      delete field.setSelectionRange;
    };
  }
  addEventListener('focusin', event => {
    const field = event.composedPath()[0];
    if (field === watched) return;
    end();
    if (field?.dataset?.semanticsRole === 'text-field') watch(field);
  }, true);
  addEventListener('keydown', event => { if (['Enter', 'Escape', 'Tab'].includes(event.key)) end(); }, true);
  addEventListener('pointerdown', event => { if (event.composedPath()[0] !== watched) end(); }, true);
})();
