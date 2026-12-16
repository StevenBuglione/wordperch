'use strict';

// The release build embeds only the public Flutter shell. Never cache API
// responses, invitations, signed redirects or URLs containing user input.
const SHELL = 'wordperch-flutter-shell-@DIGEST@';
const PATHS = /* @ASSETS@ */ [];
const scope = self.registration.scope;
const assets = new Set(PATHS.map(path => new URL(path, scope).href));
self.addEventListener('install', event => {
  event.waitUntil((async () => {
    const cache = await caches.open(SHELL);
    await cache.addAll([...assets].map(url => new Request(url, {
      mode: 'same-origin', credentials: 'omit', redirect: 'error', cache: 'reload'
    })));
    await self.skipWaiting();
  })());
});
self.addEventListener('activate', event => {
  event.waitUntil((async () => {
    for (const name of await caches.keys()) {
      if (name.startsWith('wordperch-flutter-shell-') && name !== SHELL) await caches.delete(name);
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
  const key = atRoot && request.mode === 'navigate'
    ? new URL('index.html', scope).href : url.origin + url.pathname;
  if (!assets.has(key)) return;
  // A connected launch always picks up the server build, including rollback.
  event.respondWith(fetch(request).catch(async error => {
    const copy = await (await caches.open(SHELL)).match(key);
    if (!copy) throw error;
    return copy;
  }));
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
