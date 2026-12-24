(() => {
  // WebKit may omit resultingClientId on navigation. Bind the document to
  // its release before the bootloader requests the expensive engine files.
  const release = document.querySelector('meta[name="wordperch-shell"]')?.content;
  try {
    if (release) navigator.serviceWorker?.controller?.postMessage({ shell: release });
  } catch (_) { /* The reader can start even when site data is blocked. */ }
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
  window.addEventListener('unhandledrejection', event => {
    // Dynamic import and Wasm compilation reject promises on network failure.
    // The recovery dialog owns these during startup only.
    event.preventDefault();
    fail();
  }, { signal });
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
      // The app ends the opening once its first page is ready. This is for one that never says so.
      setTimeout(() => wordperchOpening.finish(), wordperchOpening.held ? 3000 : 0);
    }));
  }, { once: true });

  const bootstrap = document.createElement('script');
  bootstrap.src = document.currentScript.dataset.bootstrap;
  document.body.appendChild(bootstrap);
})();

if ('serviceWorker' in navigator) {
  // Finish the first frame before filling the offline cache. Ask for
  // exactly the renderer that loaded, including on a compatibility retry.
  window.addEventListener('flutter-first-frame', () => {
    const loaded = performance.getEntriesByType('resource').map(r => new URL(r.name).pathname);
    const engine = ['skwasm_heavy', 'skwasm', 'webparagraph/canvaskit',
      'chromium/canvaskit', 'canvaskit'].find(id =>
        loaded.some(path => path.endsWith('/canvaskit/' + id + '.wasm')));
    const id = document.querySelector('meta[name="wordperch-shell"]').content;
    const worker = new URL('sw.js', document.baseURI);
    if (engine) worker.searchParams.set('engine', engine);
    worker.searchParams.set('release', id);
    navigator.serviceWorker.register(worker.href, { updateViaCache: 'none' })
      .catch(() => { /* A denied cache must not block reading. */ });
  }, { once: true });
}
