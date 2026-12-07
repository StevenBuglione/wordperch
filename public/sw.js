const scope = new URL('./', self.location.href)
const prefix = scope.pathname.endsWith('/wordperch/reader/') ? 'wordperch-shell-' : 'flowread-shell-'
const root = scope.href

self.addEventListener('install', event => event.waitUntil((async () => {
  const index = await fetch(root, {cache: 'no-store'})
  if (!index.ok) throw new Error('The reader is unavailable')
  const html = await index.clone().text()
  const assets = [...html.matchAll(/(?:src|href)="(\.\/assets\/[^"]+)"/g)].map(match => match[1])
  if (assets.length === 0) throw new Error('The reader build is incomplete')
  const key = prefix + assets.join(',')
  const cache = await caches.open(key)
  await cache.put(root, index)
  await cache.addAll([...assets, './flowread-icon.png', './manifest.webmanifest'].map(path => new URL(path, root).href))
  await cache.add(new URL('./wordperch-welcome.webp', root)).catch(() => {})
  await self.skipWaiting()
})()))

self.addEventListener('activate', event => event.waitUntil((async () => {
  const versions = (await caches.keys()).filter(key => key.startsWith(prefix))
  await Promise.all(versions.slice(0, -1).map(key => caches.delete(key)))
  await self.clients.claim()
})()))

self.addEventListener('fetch', event => {
  const request = event.request
  if (request.method !== 'GET' || !request.url.startsWith(root)) return
  const relative = request.url.slice(root.length)
  if (request.mode === 'navigate') {
    // Use one matching version of the reader shell and its asset files.
    event.respondWith(caches.match(root).then(cached => cached ?? fetch(request)))
  } else if (/^(?:assets\/|flowread-icon\.png$|wordperch-welcome\.webp$|manifest\.webmanifest$)/.test(relative)) {
    event.respondWith(caches.match(request).then(cached => cached ?? fetch(request)))
  }
})
