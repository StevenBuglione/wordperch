import { execFileSync } from 'node:child_process'
import { mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { expect, it } from 'vitest'
import { parseEpub } from './epub'
import { readingIndex, readingWords } from './words'
import vectors from '../fixtures/v2/reading.json'

it('preserves the v1 spine and legacy locations required to migrate the synthetic edition', () => {
  const parent = mkdtempSync(join(tmpdir(), 'wordperch-v2-fixtures-'))
  try {
    const output = join(parent, 'fixture')
    const script = fileURLToPath(new URL('../fixtures/v2/generate.py', import.meta.url))
    execFileSync('python3', [script, output])
    const file = readFileSync(join(output, 'library/Shared/Harbor/Harbor.epub'))
    const book = parseEpub(Uint8Array.from(file).buffer)
    expect(book.title).toBe(vectors.title)
    expect(book.spines).toEqual([{ spineIndex: 1, startIndex: 0 }, { spineIndex: 3, startIndex: 8 }])
    expect(book.contents.map(({ title, startIndex }) => [title, startIndex])).toEqual([
      ['Arrival', 0], ['The bell', 3], ['Return', 8], ['The keeper', 14],
    ])
    expect(book.text).toBe(vectors.resources.map(resource => resource.canonicalText.replaceAll('\n\n', '\n')).filter(Boolean).join('\n\n'))
    const words = readingWords(book.text)
    for (const anchor of vectors.anchors) {
      if (anchor.v1GlobalOffset === undefined) continue
      expect(book.text.slice(anchor.v1GlobalOffset, anchor.v1GlobalOffset + anchor.quote.length)).toBe(anchor.quote)
      expect(readingIndex(words, { index: anchor.v1LegacyIndex, textOffset: anchor.v1GlobalOffset }))
        .toBe(words.legacyStarts[anchor.v1LegacyIndex])
    }
  } finally {
    rmSync(parent, { recursive: true, force: true })
  }
})
