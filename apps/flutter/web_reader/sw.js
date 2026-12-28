'use strict';

// The release build embeds only the public Flutter shell. Never cache API
// responses, invitations, signed redirects or URLs containing user input.
const release = '@DIGEST@';
const SHELL = 'wordperch-flutter-shell-' + release;
const PATHS = /* @ASSETS@ */ {};
const scope = self.registration.scope;
const engine = new URL(self.location.href).searchParams.get('engine');
function needed(path) {
  // If resource timing is disabled, cache the entire pinned shell.
  if (!engine || !Object.hasOwn(PATHS, 'canvaskit/' + engine + '.wasm')) return true;
  if (path.startsWith('canvaskit/')) return path.startsWith('canvaskit/' + engine + '.');
  const wasm = engine.startsWith('skwasm');
  if (path.startsWith('main.dart.js')) return !wasm;
  if (path.endsWith('.wasm') || path.endsWith('.mjs')) return wasm;
  return true;
}
const assets = new Map(Object.entries(PATHS).filter(([path]) => needed(path)).map(([path, hash]) => [new URL(path, scope).href, hash]));
const entry = new URL('index.html', scope).href;
// Letters of other scripts are too many to fetch ahead. Each file is kept once a page has needed it, so a book in
// that script opens offline. Their folder is named after their contents, so a kept file is never out of date.
const LETTERS = 'wordperch-letters';
const letters = new URL('letters/@LETTERS@/', scope).href;
async function letter(request, url) {
  const cache = await caches.open(LETTERS);
  const kept = await cache.match(url).catch(() => null);
  if (kept) return kept;
  const response = await fetch(request);
  if (response.status === 200) await cache.put(url, response.clone()).catch(() => {});
  return response;
}
// A client ID is scoped to one navigation. Forgetting it on a worker
// restart is safe. That document resumes network-first requests.
const current = new Map();
function remember(id, matches) {
  current.set(id, matches);
  if (current.size > 64) current.delete(current.keys().next().value);
}
self.addEventListener('message', event => {
  if (event.source?.id && event.source.url?.startsWith(scope) &&
      typeof event.data?.shell === 'string') {
    remember(event.source.id, event.data.shell === release);
  }
});
// A rollback can reinstall an earlier release. Only reuse
// cached responses whose bytes match the current build's integrity pins.
async function matches(response, integrity) {
  if (!response?.ok) return false;
  const hash = await crypto.subtle.digest('SHA-256', await response.arrayBuffer());
  return 'sha256-' + btoa(String.fromCharCode(...new Uint8Array(hash))) === integrity;
}

self.addEventListener('install', event => {
  event.waitUntil((async () => {
    const present = await caches.has(SHELL);
    let cache = await caches.open(SHELL);
    const existing = new Set((await cache.keys()).map(request => request.url));
    // After rollback WebKit sometimes retained an empty named cache.
    // addAll resolved on that handle without storing a single response.
    // Reopen just this empty shell. Never clear account or book storage.
    if (present && !existing.size) {
      await caches.delete(SHELL);
      cache = await caches.open(SHELL);
    }
    const missing = [];
    for (const [url, integrity] of assets) {
      if (existing.has(url)) {
        if (await matches(await cache.match(url), integrity)) continue;
        await cache.delete(url);
      }
      missing.push(new Request(url, {
        integrity,
        mode: 'same-origin', credentials: 'omit', redirect: 'error', cache: url === entry ? 'reload' : self.registration.active ? 'no-cache' : 'force-cache'
      }));
    }
    // Reuse the freshly downloaded response if its integrity pin agrees.
    // A stale HTTP cache after an upgrade must never block an offline update.
    for (let i = 0; i < missing.length; i += 4) {
      const batch = missing.slice(i, i + 4);
      try {
        await cache.addAll(batch);
      } catch (_) {
        await cache.addAll(batch.map(r => new Request(r, { cache: 'reload' })));
      }
    }
    const stored = new Set((await cache.keys()).map(request => request.url));
    if ([...assets.keys()].some(url => !stored.has(url))) {
      throw new Error('Incomplete WordPerch reader cache');
    }
    await self.skipWaiting();
  })());
});
self.addEventListener('activate', event => {
  event.waitUntil((async () => {
    for (const name of await caches.keys()) {
      if (name.startsWith('wordperch-flutter-shell-') && name !== SHELL) await caches.delete(name);
    }
    const kept = await caches.open(LETTERS);
    for (const request of await kept.keys()) {
      if (!request.url.startsWith(letters)) await kept.delete(request);
    }
    await self.clients.claim();
  })());
});
self.addEventListener('fetch', event => {
  const request = event.request;
  if (request.method !== 'GET') return;
  const url = new URL(request.url);
  if (!url.href.startsWith(scope)) return;
  const atRoot = url.origin + url.pathname === scope;
  const navigation = request.mode === 'navigate';
  const key = atRoot && navigation ? entry : url.origin + url.pathname;
  if (key.startsWith(letters) && !url.search && !request.headers.has('range')) {
    event.respondWith(letter(request, key));
    return;
  }
  if (!assets.has(key) || request.headers.has('range')) return;
  event.respondWith((async () => {
    const cached = () => caches.match(key, { cacheName: SHELL });
    if (!navigation && key !== entry && !url.search && current.get(event.clientId)) {
      const copy = await cached().catch(() => null);
      if (copy) return copy;
    }
    let response;
    try {
      response = await fetch(request);
    } catch (error) {
      // If a new entry page arrived just before a disconnect, never mix
      // that release with this worker's same-name script or renderer.
      if (!navigation && current.get(event.clientId) === false) throw error;
      const copy = await cached();
      if (!copy) throw error;
      return copy;
    }
    // Always check the entry document on the server. A deployment,
    // rollback or missing client ID must bypass the old worker's asset list.
    if (navigation && key === entry && response.ok && event.resultingClientId) {
      const html = await response.clone().text().catch(() => '');
      const matches = html.includes('<meta name="wordperch-shell" content="' + release + '">');
      remember(event.resultingClientId, matches);
    }
    return response;
  })());
});
// For an alert without words of its own. A worker can't see the language chosen in WordPerch, only the browser's.
const texts = /* @TEXTS@ */ {"en": {"hostNews": "News from your server", "hostNewsOpen": "Open your Inbox to see it."}, "es": {"hostNews": "Novedades de tu servidor", "hostNewsOpen": "Abre tu bandeja de entrada para verlas."}};
const words = texts[self.navigator.language?.slice(0, 2)] || texts.en;
// The message is encrypted for this browser alone (RFC 8291); the browser has already decrypted it here.
self.addEventListener('push', (event) => {
  let message = null;
  try { message = event.data ? event.data.json() : null; } catch (e) { message = null; }
  const title = message && typeof message.title === 'string' ? message.title : words.hostNews;
  const body = message && typeof message.body === 'string' ? message.body : words.hostNewsOpen;
  // The news's own ID as the tag: the open app's alert for the same news replaces this one, not doubles it.
  const tag = message && typeof message.id === 'string' ? message.id : 'wordperch';
  event.waitUntil(self.registration.showNotification(title, { body, tag, data: { kind: message && message.kind } }));
});

// Opening an alert opens the Inbox, in a WordPerch tab that's already open if there is one.
self.addEventListener('notificationclick', (event) => {
  event.notification.close();
  const inbox = new URL('./#/inbox', self.registration.scope).href;
  event.waitUntil((async () => {
    const open = await self.clients.matchAll({ type: 'window', includeUncontrolled: true });
    for (const client of open) {
      if (client.url.startsWith(self.registration.scope)) {
        try { await client.navigate(inbox); } catch (e) {}
        return client.focus();
      }
    }
    return self.clients.openWindow(inbox);
  })());
});

// When the browser renews the subscription itself, WordPerch tells your server the new one the next time it opens;
// until then the old one answers "gone" and the server drops it.
