const scope = new URL('./', self.location.href)
const prefix = `wordperch-v2:${scope.pathname}:`
const version = self.WORDPERCH_SHELL_VERSION
const cacheName = prefix + version
const paths = new Set(self.WORDPERCH_SHELL_FILES.map(path => new URL(path, scope).href))

self.addEventListener('install', event => event.waitUntil((async () => {
  const cache = await caches.open(cacheName)
  await cache.addAll([scope.href, ...paths])
  await self.skipWaiting()
})()))

self.addEventListener('activate', event => event.waitUntil((async () => {
  const stale = (await caches.keys()).filter(name => name.startsWith(prefix) && name !== cacheName)
  await Promise.all(stale.map(name => caches.delete(name)))
  await self.clients.claim()
})()))

self.addEventListener('fetch', event => {
  const request = event.request
  if (request.method !== 'GET') return
  const url = new URL(request.url)
  const shellNavigation = request.mode === 'navigate' && url.origin === scope.origin && url.pathname === scope.pathname
  if (!shellNavigation && !paths.has(url.href)) return
  event.respondWith(caches.open(cacheName).then(async cache => {
    const cached = await cache.match(shellNavigation ? scope.href : request)
    return cached ?? fetch(request)
  }))
})
