import { getTextWidth, pxTruncate } from '@evenrealities/pretext'
import type { WordToken } from './words'

// Selection lives in its own native container. Context uses the book's spacing
// and stops at paragraph boundaries so punctuation stays attached to its text.
export function browseWords(source: string, tokens: WordToken[], index: number) {
  const width = 516
  function context(direction: -1 | 1) {
    const lines: string[] = []
    let line = ''
    for (let i = index + direction; i >= 0 && i < tokens.length && Math.abs(i-index) <= 32; i += direction) {
      const adjacent = tokens[i-direction]
      const token = tokens[i]
      const gap = direction === 1 ? source.slice(adjacent.end,token.start) : source.slice(token.end,adjacent.start)
      if (gap.includes('\n')) break
      const space = gap.length ? ' ' : ''
      const candidate = !line ? token.text : direction === 1 ? line + space + token.text : token.text + space + line
      if (line && getTextWidth(candidate) > width) {
        lines.push(line)
        if (lines.length === 2) break
        line = pxTruncate(token.text,width)
      } else line = pxTruncate(candidate,width)
    }
    if (line && lines.length < 2) lines.push(line)
    return (direction === -1 ? lines.reverse() : lines).join('\n')
  }
  const word = tokens[index]?.text ?? ''
  const passage = {before:context(-1), after:context(1)}
  return {design:{kind:'passage' as const,title:'Read in context',context:{...passage,word},foot:'Scroll by word · Tap to read here'},
    word, passage, status:`Word ${index + 1} of ${tokens.length} · Tap to read here`}
}
