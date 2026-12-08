import { spawnSync } from 'node:child_process'
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import { encodeQrMatrix, qrSvgDataUri, renderQrSvg } from '../apps/web/qr-svg'

function renderPgm(text: string, scale = 6): Buffer {
  const {size, modules} = encodeQrMatrix(text)
  const quiet = 4
  const total = (size + quiet * 2) * scale
  const header = Buffer.from(`P5\n${total} ${total}\n255\n`, 'ascii')
  const pixels = Buffer.alloc(total * total, 255)
  for (let r = 0; r < size; r++) {
    for (let c = 0; c < size; c++) {
      if (!modules[r * size + c]) continue
      const y0 = (r + quiet) * scale
      const x0 = (c + quiet) * scale
      for (let dy = 0; dy < scale; dy++) {
        pixels.fill(0, (y0 + dy) * total + x0, (y0 + dy) * total + x0 + scale)
      }
    }
  }
  return Buffer.concat([header, pixels])
}

function zbarDecode(text: string): string | null {
  const probe = spawnSync('zbarimg', ['--version'], {encoding: 'utf8'})
  if (probe.status !== 0) return null
  const dir = mkdtempSync(join(tmpdir(), 'wp-qr-'))
  try {
    const file = join(dir, 'code.pgm')
    writeFileSync(file, renderPgm(text))
    const result = spawnSync('zbarimg', ['--raw', '-q', file], {encoding: 'utf8'})
    expect(result.status, result.stderr).toBe(0)
    return result.stdout.replace(/\r?\n$/, '')
  } finally {
    rmSync(dir, {recursive: true, force: true})
  }
}

describe('qr-svg', () => {
  it('encodes finder patterns, timing patterns, dark module, and SVG data URI', () => {
    const url = 'https://wordperch.tailnet.ts.net/reader/?pair=2345ABCD'
    const qr = encodeQrMatrix(url)
    expect(qr.version).toBe(4)
    expect(qr.size).toBe(33)
    expect(qr.modules.length).toBe(33 * 33)
    const at = (r: number, c: number) => qr.modules[r * qr.size + c]
    // Top-left 7x7 finder center and outer ring
    expect(at(0, 0)).toBe(true)
    expect(at(1, 1)).toBe(false)
    expect(at(3, 3)).toBe(true)
    expect(at(7, 7)).toBe(false)
    // Timing pattern
    expect(at(6, 8)).toBe(true)
    expect(at(6, 9)).toBe(false)
    expect(at(8, 6)).toBe(true)
    expect(at(9, 6)).toBe(false)
    // Fixed dark module at (4*v + 9, 8)
    expect(at(qr.size - 8, 8)).toBe(true)

    const svg = renderQrSvg(url)
    expect(svg.startsWith('<svg ')).toBe(true)
    expect(svg.endsWith('</svg>')).toBe(true)
    expect(svg).toContain('viewBox="0 0 41 41"')
    expect(qrSvgDataUri(url).startsWith('data:image/svg+xml;charset=utf-8,')).toBe(true)
  })

  it('produces camera-decodable QR codes across versions 1 through 10', () => {
    const payloads = [
      'http://a/?p=1',                                                            // V1 (13B)
      'http://127.0.0.1:8785/?p=1',                                               // V2 (26B)
      'https://wp.ts.net/reader/?pair=2345ABCD',                                  // V3 (39B)
      'https://wordperch.tail80c491.ts.net/reader/?pair=2345ABCD',                // V4 (57B)
      'https://wordperch.tail80c491.ts.net:8443/prefix/reader/?pair=BCDFGHJK',    // V5 (72B)
      'https://a.b.c/' + 'x'.repeat(85) + '?pair=2345ABCD',                       // V6 (113B -> V7)
      'https://a.b.c/' + 'y'.repeat(78) + '?pair=2345ABCD',                       // V6 (106B exact)
      'https://a.b.c/' + 'z'.repeat(94) + '?pair=2345ABCD',                       // V7 (122B exact)
      'https://a.b.c/' + 'q'.repeat(124) + '?pair=2345ABCD',                      // V8 (152B exact)
      'https://a.b.c/' + 'r'.repeat(152) + '?pair=2345ABCD',                      // V9 (180B exact)
      'https://a.b.c/' + 's'.repeat(185) + '?pair=2345ABCD',                      // V10 (213B exact)
    ]
    const seenVersions = new Set<number>()
    for (const payload of payloads) {
      const qr = encodeQrMatrix(payload)
      seenVersions.add(qr.version)
      const decoded = zbarDecode(payload)
      if (decoded !== null) expect(decoded).toBe(payload)
    }
    expect(Array.from(seenVersions).sort((a, b) => a - b)).toEqual([1, 2, 3, 4, 5, 6, 7, 8, 9, 10])
  })

  it('rejects payloads exceeding Version 10 capacity', () => {
    expect(() => encodeQrMatrix('a'.repeat(214))).toThrow(/too long/i)
  })
})
