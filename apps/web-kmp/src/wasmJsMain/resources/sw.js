// WordPerch's service worker. It keeps a copy of the app itself, so a browser opens WordPerch, and the books saved in
// it, while your server can't be reached; and it shows news your server pushes while WordPerch is closed.
// It never keeps anything from your server's API: no book, note, place or answer is stored here.
'use strict';

const SHELL = 'wordperch-shell-v1';
// Files named by their content (6c56c39d16176f79727d.wasm) never change, so the kept copy is used first.
const HASHED = /\/[0-9a-f]{16,}\.(wasm|js|mjs)$/;

self.addEventListener('install', () => self.skipWaiting());
self.addEventListener('activate', (event) => event.waitUntil((async () => {
  for (const name of await caches.keys()) if (name.startsWith('wordperch-shell-') && name !== SHELL) await caches.delete(name);
  await self.clients.claim();
})()));

async function keep(request, response) {
  if (!response || !response.ok || response.type !== 'basic') return;
  const cache = await caches.open(SHELL);
  await cache.put(request, response);
  // Older builds' files go once there are many; the newest stay. The page, script and pictures are replaced in place.
  const built = (await cache.keys()).filter((r) => HASHED.test(new URL(r.url).pathname));
  for (const old of built.slice(0, Math.max(0, built.length - 8))) await cache.delete(old);
}

self.addEventListener('fetch', (event) => {
  const request = event.request;
  if (request.method !== 'GET') return;
  const url = new URL(request.url);
  // Only the app's own files, under this worker's scope; the API and everything else go straight to the network.
  if (url.origin !== self.location.origin || !url.href.startsWith(self.registration.scope) || url.pathname.includes('/api/')) return;
  const page = request.mode === 'navigate';
  const key = page ? new Request(new URL('./', self.registration.scope).href) : request;
  if (!page && HASHED.test(url.pathname)) {
    event.respondWith((async () => {
      const kept = await caches.match(key);
      if (kept) return kept;
      const fresh = await fetch(request);
      event.waitUntil(keep(key, fresh.clone()));
      return fresh;
    })());
    return;
  }
  // Everything else: the server's copy when it answers, so a new build arrives at once; the kept one when it doesn't.
  event.respondWith((async () => {
    try {
      const fresh = await fetch(request);
      event.waitUntil(keep(key, fresh.clone()));
      return fresh;
    } catch (offline) {
      const kept = await caches.match(key);
      if (kept) return kept;
      throw offline;
    }
  })());
});

// The message is encrypted for this browser alone (RFC 8291); the browser has already decrypted it here.
self.addEventListener('push', (event) => {
  let message = null;
  try { message = event.data ? event.data.json() : null; } catch (e) { message = null; }
  const title = message && typeof message.title === 'string' ? message.title : 'News from your server';
  const body = message && typeof message.body === 'string' ? message.body : 'Open your Inbox to see it.';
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
