// Rebuild the platform-neutral artwork with Node and ImageMagick 7 + librsvg.
// The only authored masters are icon.svg and its optical variant small.svg.
import { execFileSync } from 'node:child_process'
import { readFileSync, writeFileSync, mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import assert from 'node:assert/strict'

process.chdir(fileURLToPath(new URL('.', import.meta.url)))
const check = process.argv.includes('--check')
const tmp = mkdtempSync(join(tmpdir(), 'wordperch-art-'))
const magick = (...args) => execFileSync('magick', args.map(String), {maxBuffer: 10 * 1024 * 1024})
const emit = (name, data) => {
  if (check) assert.equal(readFileSync(name, 'utf8'), data, 'Run node design/brand/export.mjs to refresh ' + name)
  else writeFileSync(name, data)
}

function layers() {
  const icon = readFileSync('icon.svg', 'utf8')
  const field = icon.replace(/^  <defs>[^]*?<\/defs>\n/m, '')
    .replace(/^  <path id="(?:book|bird)"[^>]*>\n/gm, '')
  const mark = icon.replace(/^  <path id="field"[^>]*>\n/m, '')
  const mono = mark.replace(/^  <defs>[^]*?<\/defs>\n/m, '').replace(/url\(#(?:gold|paper)\)/g, '#FFFFFF')
  emit('foreground.svg', mark)
  emit('background.svg', field)
  emit('monochrome.svg', mono)
}

function validate() {
  for (const file of ['icon.svg', 'small.svg', 'background.svg']) {
    const svg = readFileSync(file, 'utf8')
    assert.match(svg, /<path id="field" fill="#000000" d="M0 0L1024 0L1024 1024L0 1024Z"\/>/)
    assert.deepEqual(Array.from(svg.matchAll(/<path id="([^"]+)"/g), m => m[1]),
      file === 'background.svg' ? ['field'] : ['field', 'bird', 'book'])
  }
  assert(!magick('background.svg', '-depth', 8, 'rgb:-').some(Boolean), 'Background must be pure black')
  const args = ['-background', 'none', '-density', 288, 'icon.svg', '-resize', '1024x1024', '-strip', '-depth', 8]
  if (!check) magick(...args, 'PNG24:icon-1024.png')
  else {
    const dimensions = magick('identify', '-format', '%wx%h %[channels]', 'icon-1024.png').toString()
    assert.match(dimensions, /^1024x1024 srgb\b/)
    assert(magick(...args, 'rgb:-').equals(magick('icon-1024.png', '-depth', 8, 'rgb:-')), 'Stale icon-1024.png')
  }
  for (const name of ['foreground', 'monochrome']) {
    const alpha = magick('-background', 'none', name+'.svg', '-alpha', 'extract', '-depth', 8, 'gray:-')
    assert.equal(alpha.length, 1024 * 1024)
    assert.equal(alpha[320 * 1024 + 661], 0, name + ' lost the eye cutout')
    assert.equal(alpha[320 * 1024 + 622], 255, name + ' lost the head')
    assert.equal(alpha[532 * 1024 + 531], 0, name + ' lost the wing cutout')
    let radius = 0
    for (let i = 0; i < alpha.length; i++) {
      if (alpha[i]) {
        const dx = Math.abs((i % 1024) - 511.5) + .5
        const dy = Math.abs(Math.floor(i / 1024) - 511.5) + .5
        radius = Math.max(radius, Math.hypot(dx, dy))
      }
    }
    const adaptive = radius * .72 * 108 / 1024
    const maskable = radius * .94 / 1024
    assert(adaptive <= 33 && maskable <= .40, name + ' exceeds the mask clearance')
    console.log(name, 'radius', radius.toFixed(2), 'Android', adaptive.toFixed(2), 'dp, web', (100 * maskable).toFixed(2) + '%')
  }
}

// Masks only appear on the review sheet. Source files always have square canvases.
function proof() {
  const board = ['-size', '1280x768', 'xc:#F6F5F1']
  const font = '../../ui/kit/src/commonMain/composeResources/font/'
  const label = (text, x, y, size, color = '#505156', face = 'inter') =>
    board.push('-font', font + face + '.ttf', '-pointsize', size, '-fill', color, '-gravity', 'NorthWest',
      '-annotate', '+' + x + '+' + y, text)
  function tile(x, y, size, corner, tint = false) {
    const file = join(tmp, x + '-' + y + '.png')
    const w = size * 3
    const source = tint ? ['-size', w+'x'+w, 'xc:black', '(', '-background', 'none', 'monochrome.svg',
      '-resize', w + 'x' + w, ')', '-compose', 'Over', '-composite']
      : ['-background', 'none', size <= 32 ? 'small.svg' : 'icon.svg', '-resize', w + 'x' + w]
    const mask = corner > 0 ? ['(', '-size', w+'x'+w, 'xc:black', '-fill', 'white', '-draw',
      'roundrectangle 0,0,'+(w-1)+','+(w-1)+' '+corner*w+','+corner*w, '-alpha', 'off', ')',
      '-compose', 'CopyOpacity', '-composite', '-compose', 'Over'] : []
    magick(...source, ...mask, '-resize', size+'x'+size, file)
    board.push(file, '-gravity', 'NorthWest', '-geometry', '+'+x+'+'+y, '-compose', 'Over', '-composite')
  }
  label('WordPerch', 66, 47, 59, '#171719', 'newsreader')
  label('APP ICONS    /    2.0', 1040, 70, 17)
  board.push('-stroke', '#DAD9D4', '-strokewidth', 1, '-draw', 'line 70,137 1210,137 line 640,442 1210,442', '-stroke', 'none')
  tile(70, 188, 480, .224)
  label('Primary mark', 70, 692, 20)
  tile(640, 188, 158, .50)
  tile(847, 188, 158, .14)
  tile(1052, 188, 158, .224, true)
  label('Circle', 690, 368, 18)
  label('Rounded', 888, 368, 18)
  label('Monochrome', 1074, 368, 18)
  label('At actual size', 640, 483, 26, '#171719')
  for (const [x, size] of [[688, 96], [817, 64], [928, 48], [1022, 32], [1109, 24], [1191, 16]]) {
    tile(x - size / 2, 607 - size / 2, size, size <= 32 ? 0 : .224)
    label(size+' px', x - 22, 690, 16)
  }
  magick(...board, '-strip', '-depth', 8, 'PNG24:proof.png')
}

try {
  layers()
  validate()
  if (!check) proof()
} finally {
  rmSync(tmp, { recursive: true, force: true })
}
