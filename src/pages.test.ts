import { describe, expect, it } from 'vitest'
import { pageAt, paginate } from './pages'
import { readingWords } from './words'

describe('reader pages', () => {
  it('keeps page turns at nearby paragraph breaks and preserves every word at chapter boundaries', () => {
    const text = 'a b c d\ne f g h i j k\nl m n o p q r'
    const {tokens} = readingWords(text)
    const pages = paginate(text, tokens, [{startIndex: 0}, {startIndex: 11}], 6)
    expect(pages.map(({start, end}) => [start, end])).toEqual([[0, 4], [4, 10], [10, 11], [11, 17], [17, 18]])
    expect(pageAt(pages, 3)).toBe(0)
    expect(pageAt(pages, 4)).toBe(1)
    expect(pageAt(pages, 11)).toBe(3)
  })
})
