const segmenter = typeof Intl.Segmenter === 'function'
  ? new Intl.Segmenter(undefined, {granularity: 'grapheme'})
  : undefined

/** The fixation index follows the same length-based rule as Kindle FlowRead. */
export function focusParts(text: string): [string, string, string] {
  const glyphs = segmenter ? Array.from(segmenter.segment(text), entry => entry.segment) : Array.from(text)
  const letters = glyphs.map((glyph, index) => /[\p{L}\p{N}]/u.test(glyph) ? index : -1).filter(index => index >= 0)
  if (!letters.length) return [text, '', '']
  const offset = letters.length <= 2 ? 0 : 1 + Math.floor((letters.length - 3) / 3)
  const index = letters[offset]
  return [glyphs.slice(0, index).join(''), glyphs[index], glyphs.slice(index + 1).join('')]
}
