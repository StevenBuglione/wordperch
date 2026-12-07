import { anchorQuote } from './core/wordperch-reader-core.mjs'

type Vectors = {
  resources: { file: string; canonicalText: string }[]
  anchors: { file: string; startUtf16: number; endUtf16: number; quote: string }[]
  invalidOffsets: { file: string; at: number }[]
}

const response = await fetch('./reading.json')
if (!response.ok) throw new Error('Reading fixture unavailable')
const vectors: Vectors = await response.json()
const resources = new Map(vectors.resources.map(({ file, canonicalText }) => [file, canonicalText]))
const text = (file: string): string => {
  const value = resources.get(file)
  if (value === undefined) throw new Error('Unknown fixture resource')
  return value
}
for (const { file, startUtf16, endUtf16, quote } of vectors.anchors) {
  if (anchorQuote(text(file), startUtf16, endUtf16) !== quote) throw new Error('Anchor quote mismatch')
}
for (const { file, at } of vectors.invalidOffsets) {
  if (anchorQuote(text(file), at, at) != null) throw new Error('Accepted a split surrogate pair')
}
document.body.dataset.result = 'passed'
