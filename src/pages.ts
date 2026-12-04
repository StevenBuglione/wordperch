export type ReaderPage = {start: number; end: number; number: number; count: number}

export function paginate(text: string, tokens: WordToken[], sections: {startIndex: number}[], pageWords: number): ReaderPage[] {
  const boundaries = [0, ...sections.map(section => section.startIndex).filter(start => start > 0 && start < tokens.length), tokens.length]
  const pages: ReaderPage[] = []
  for (let section = 1; section < boundaries.length; section += 1) {
    const sectionEnd = boundaries[section]
    const starts: number[] = []
    for (let start = boundaries[section - 1]; start < sectionEnd;) {
      starts.push(start)
      const limit = Math.min(sectionEnd, start + pageWords)
      let next = limit
      if (limit < sectionEnd) {
        const minimum = start + Math.ceil(pageWords * 0.65)
        for (let index = limit; index >= minimum; index -= 1) {
          const previous = tokens[index - 1]
          if (text.slice(previous.end, tokens[index].start).includes('\n')) {
            next = index
            break
          }
        }
      }
      start = next
    }
    starts.forEach((start, index) => pages.push({start, end: starts[index + 1] ?? sectionEnd, number: index + 1, count: starts.length}))
  }
  return pages
}

export function pageAt(pages: ReaderPage[], word: number) {
  let low = 0
  let high = pages.length
  while (low < high) {
    const midpoint = (low + high) >>> 1
    if (pages[midpoint].end <= word) low = midpoint + 1
    else high = midpoint
  }
  return low
}
import type { WordToken } from './words'
