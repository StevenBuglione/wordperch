(() => {
  const opening = document.getElementById('opening');
  const recovery = document.getElementById('recovery');
  const lifecycle = new AbortController();
  const signal = lifecycle.signal;
  let failed = false;
  const failureMessage = document.getElementById('detail').textContent;

  function problem(message) {
    document.getElementById('detail').textContent = message;
    if (!recovery.open) recovery.showModal();
  }

  function fail() {
    failed = true;
    problem(failureMessage);
  }

  if (typeof WebAssembly !== 'object') {
    problem('This browser needs a newer version of WebAssembly. Update your browser or open WordPerch on another device.');
    return;
  }

  // A script may fail before Flutter can render an error. Ignore unrelated
  // assets (e.g. a missing cover) and never resubmit a request on our own.
  window.addEventListener('error', event => {
    if (event.target === window || event.target instanceof HTMLScriptElement) fail();
  }, { capture: true, signal });
  window.addEventListener('unhandledrejection', fail, { signal });
  const slow = setTimeout(() => {
    if (!failed) problem('Loading is taking longer than usual. You can wait or try again.');
  }, 30000);

  // Canvas events do not cross the renderer's shadow boundary. Observe the
  // host during startup only, including the first two presentation frames.
  const roots = new WeakSet();
  function watch(root) {
    if (!root || roots.has(root)) return;
    roots.add(root);
    root.addEventListener('webglcontextlost', fail, { capture: true, signal });
  }
  function watchRenderer() {
    for (const host of document.querySelectorAll('flutter-view, flt-glass-pane')) {
      watch(host.shadowRoot);
    }
  }
  watch(document);
  const observer = new MutationObserver(watchRenderer);
  observer.observe(document.body, { childList: true, subtree: true });
  window.addEventListener('flutter-first-frame', () => {
    watchRenderer();
    requestAnimationFrame(() => requestAnimationFrame(() => {
      clearTimeout(slow);
      observer.disconnect();
      lifecycle.abort();
      if (failed) return;
      recovery.close();
      opening.remove();
    }));
  }, { once: true });

  const bootstrap = document.createElement('script');
  bootstrap.src = document.currentScript.dataset.bootstrap;
  document.body.appendChild(bootstrap);
})();

if ('serviceWorker' in navigator) {
  navigator.serviceWorker.register('./sw.js', { updateViaCache: 'none' })
    .catch(() => { /* A denied cache must not block connected reading. */ });
}
