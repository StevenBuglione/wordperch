import { readFile, writeFile } from 'node:fs/promises'
import { join } from 'node:path'
import { defineConfig } from 'vite'

export default defineConfig(({ mode }) => ({
  base: './',
  server: { host: true, port: 5173 },
  publicDir: mode === 'server' ? false : 'public',
  build: {
    target: 'es2022',
    assetsInlineLimit: name => name.endsWith('.woff2') ? true : undefined,
    ...(mode === 'server' ? { rolldownOptions: { input: 'server.html' } } : {}),
  },
  plugins: mode === 'server' ? [{
    name: 'wordperch-v2-offline-shell',
    apply: 'build',
    async writeBundle({dir}, bundle) {
      if (!dir) return
      const worker = await readFile(new URL('./apps/web/sw.js', import.meta.url), 'utf8')
      const files = Object.keys(bundle).filter(path => path.startsWith('assets/')).sort()
      await writeFile(join(dir, 'sw.js'),
        `self.WORDPERCH_SHELL_VERSION = ${JSON.stringify(files.join(','))};\n` +
        `self.WORDPERCH_SHELL_FILES = ${JSON.stringify(files)};\n` + worker)
    },
  }] : [{
    name: 'wordperch-reader-service-worker',
    apply: 'build',
    async writeBundle({dir}, bundle) {
      if (!dir) return
      const gateway = process.env.VITE_WORDPERCH_SHARED_GATEWAY
      if (gateway) {
        const widgetPath = join(dir, 'widget/manifest.json')
        const widget = JSON.parse(await readFile(widgetPath, 'utf8'))
        widget.data.endpoint = widget.data.request.url = gateway.replace(/\/$/, '') + '/widget'
        await writeFile(widgetPath, JSON.stringify(widget, null, 2) + '\n')
      }
      const worker = await readFile(new URL('./public/sw.js', import.meta.url), 'utf8')
      // A different shell must trigger a service worker update on installed iPhones.
      const assets = Object.keys(bundle).sort().join(', ')
      await writeFile(join(dir, 'sw.js'), `// Reader build: ${assets}\n${worker}`)
    },
  }],
}))
