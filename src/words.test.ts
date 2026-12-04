import { expect, it } from 'vitest'
import { readingIndex, readingWords, wordPosition } from './words'

it('separates joined punctuation without breaking grammar or structured text', () => {
  const text = "he said...“don’t” word—word well-known John's 1,234.56 07:30 U.S.A.,then e.g. A.B. support@example.com example.com,again"
  expect(readingWords(text).tokens.map(token => token.text)).toEqual([
    'he', 'said...', '“don’t”', 'word—', 'word', 'well-known', "John's", '1,234.56', '07:30',
    'U.S.A.,', 'then', 'e.g.', 'A.B.', 'support@example.com', 'example.com,', 'again',
  ])
})

it('decodes typographic entities and preserves the exact source positions', () => {
  const text = 'the&hellip;something..else don&rsquo;t'
  const words = readingWords(text)
  expect(words.tokens.map(token => [token.text, text.slice(token.start, token.end)])).toEqual([
    ['the…', 'the&hellip;'], ['something..', 'something..'], ['else', 'else'], ['don’t', 'don&rsquo;t'],
  ])
  expect(wordPosition(words, 2)).toEqual({index: 0, textOffset: 22})
  expect(readingIndex(words, wordPosition(words, 2))).toBe(2)
  expect(readingIndex(words, {index: 1})).toBe(3)
})

it('attaches spaced punctuation to the word before it and honors zero-width breaks', () => {
  const words = readingWords('Wait ... now\u200bplease')
  expect(words.tokens.map(token => token.text)).toEqual(['Wait ...', 'now', 'please'])
  expect(readingIndex(words, {index: 1})).toBe(0)
})
