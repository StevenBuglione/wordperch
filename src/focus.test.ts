import { describe, expect, it } from 'vitest'
import { focusParts } from './focus'

describe('FlowRead fixation letter', () => {
  it.each([
    ['I', ['', 'I', '']],
    ['to', ['', 't', 'o']],
    ['reading', ['re', 'a', 'ding']],
    ['“reading,”', ['“re', 'a', 'ding,”']],
    ['re\u0301a', ['r', 'e\u0301', 'a']],
    ['…', ['…', '', '']],
  ])('keeps %s intact with at most one fixation grapheme', (word, expected) => {
    expect(focusParts(word)).toEqual(expected)
    expect(focusParts(word).join('')).toBe(word)
  })
})
