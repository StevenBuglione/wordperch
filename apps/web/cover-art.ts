export function fallbackArtUri(title: string): string {
  let hash = 0
  for (let i = 0; i < title.length; i++) hash = ((hash << 5) - hash + title.charCodeAt(i)) | 0
  const palettes = [
    ['#152836', '#0c161e', '#a2e0d2'],
    ['#2a1e2e', '#110e16', '#e0bfa2'],
    ['#1b2d2a', '#0c1514', '#a2d9c8'],
    ['#232638', '#0e1018', '#b8c8e8'],
  ]
  const [c1, c2, glow] = palettes[Math.abs(hash) % palettes.length]
  const initial = (title.trim()[0] || 'W').toUpperCase().replace(/[<>&"]/g, '')
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 640 400"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stop-color="${c1}"/><stop offset="100%" stop-color="${c2}"/></linearGradient><radialGradient id="r" cx="76%" cy="32%" r="58%"><stop offset="0%" stop-color="${glow}" stop-opacity="0.28"/><stop offset="100%" stop-color="${glow}" stop-opacity="0"/></radialGradient></defs><rect width="640" height="400" fill="url(#g)"/><rect width="640" height="400" fill="url(#r)"/><text x="480" y="255" text-anchor="middle" font-family="Georgia,serif" font-size="220" fill="${glow}" fill-opacity="0.16">${initial}</text></svg>`
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`
}
