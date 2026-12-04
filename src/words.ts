export type WordPosition = {index: number; textOffset?: number}
export type WordToken = {text: string; start: number; end: number; legacyIndex: number}
export type ReadingWords = {tokens: WordToken[]; legacyStarts: number[]}

const namedPunctuation: Record<string, string> = {
  hellip: '…', mdash: '—', ndash: '–', lsquo: '‘', rsquo: '’', ldquo: '“', rdquo: '”', shy: '\u00ad',
}
const namedEntity = /&(hellip|[mn]dash|[lr][sd]quo|shy);/gi
const separators = /[.!?…。！？,;:，；：、]+|[—–]+|--+|\u200b/gu
const lettersOrDigits = /[\p{L}\p{N}]/u
const detachedPunctuation = /^[.!?…。！？,;:，；：、—–]+[”’»\])}]*$/u
const openingQuotes = /^[“‘«"'([{]+/u
const closingQuotes = /[”’»"'\])}]+$/u
const initialism = /^(?:\p{L}\.)+\p{L}\.?(?:['’]\p{L}+)?$/u
const initialismPrefix = /^(?:(?:\p{L}\.){2,}|ph\.d\.|\p{N}*[ap]\.m\.)/iu
const link = /^(?:(?:https?:\/\/|www\.)\S+|[a-z\d.!#$%&'*+/=?^_`{|}~-]+@[a-z\d.-]+\.[a-z]{2,}|[a-z\d-]+(?:\.[a-z\d-]+)*\.(?:com|org|net|edu|gov|io|co|ai|uk|de|fr|au|ca)(?:\/\S*)?)[.,!?;:]*$/i
const nonterminalTitles = new Set(['mr.', 'mrs.', 'ms.', 'dr.', 'prof.', 'st.', 'jr.', 'sr.', 'rev.', 'gen.', 'sgt.', 'lt.', 'mt.', 'no.', 'vs.', 'e.g.', 'i.e.', 'ph.d.'])
const identity = (index: number) => index

function decodePunctuation(value: string) {
  if (!value.includes('&')) return {display: value, sourceOffset: identity}
  const changes: {end: number; removed: number}[] = []
  let removed = 0
  const display = value.replace(namedEntity, (entity, name: string, start: number) => {
    const end = start - removed + 1
    removed += entity.length - 1
    changes.push({end, removed})
    return namedPunctuation[name.toLowerCase()]
  })
  let changeIndex = 0
  return {
    display,
    sourceOffset(index: number) {
      while (changeIndex < changes.length && changes[changeIndex].end <= index) changeIndex++
      return index + (changes[changeIndex - 1]?.removed ?? 0)
    },
  }
}

export function readingWords(text: string): ReadingWords {
  const tokens: WordToken[] = []
  const legacyStarts: number[] = []
  for (const match of text.matchAll(/\S+/gu)) {
    const legacyIndex = legacyStarts.length
    const offset = match.index!
    const {display, sourceOffset} = decodePunctuation(match[0])
    const previous = tokens.at(-1)
    if (previous && detachedPunctuation.test(display) && !text.slice(previous.end, offset).includes('\n')) {
      previous.text += text.slice(previous.end, offset) + display
      previous.end = offset + match[0].length
      legacyStarts.push(tokens.length - 1)
      continue
    }
    legacyStarts.push(tokens.length)
    let start = 0
    const add = (end: number, stop = end) => {
      tokens.push({text: display.slice(start, stop), start: offset + sourceOffset(start),
        end: offset + sourceOffset(end), legacyIndex})
      start = end
    }
    if (!link.test(display.replace(openingQuotes, '').replace(closingQuotes, ''))) {
      for (const separator of display.matchAll(separators)) {
        const at = separator.index!
        if (at < start) continue
        const punctuation = separator[0]
        let end = at + punctuation.length
        const left = display.slice(start, at)
        if (!lettersOrDigits.test(left) || !lettersOrDigits.test(display.slice(end))) continue
        if (/^[.,:–]$/.test(punctuation) && /\p{N}$/u.test(left) && /^\p{N}/u.test(display.slice(end))) continue
        if (punctuation === '.') {
          const rest = display.slice(start, start + 512)
          const current = rest.replace(openingQuotes, '')
          const atInWord = at - start - (rest.length - current.length)
          const abbreviation = current.match(initialismPrefix)?.[0]
          const address = current.split(/[,;!?]/u, 1)[0]
          if (initialism.test(current.replace(closingQuotes, '')) || (abbreviation && atInWord < abbreviation.length - 1) ||
              (atInWord < address.length - 1 && link.test(address))) continue
        }
        while (/[”’»\])}]/u.test(display[end] ?? '') || (display[end] === '"' && display[start] === '"')) end++
        add(end, punctuation === '\u200b' ? at : end)
        if (link.test(display.slice(start).replace(openingQuotes, '').replace(closingQuotes, ''))) break
      }
    }
    if (start < display.length) add(display.length)
  }
  return {tokens, legacyStarts}
}

export function readingIndex(words: ReadingWords, position: WordPosition) {
  const {tokens, legacyStarts} = words
  const fallback = legacyStarts[Math.max(0, Math.trunc(position.index))] ?? Math.max(0, tokens.length - 1)
  const offset = position.textOffset
  if (offset === undefined || !Number.isSafeInteger(offset) || offset < 0) return fallback
  let low = 0
  let high = tokens.length
  while (low < high) {
    const middle = (low + high) >>> 1
    if (tokens[middle].start < offset) low = middle + 1
    else high = middle
  }
  return tokens[low]?.start === offset && tokens[low].legacyIndex === position.index ? low : fallback
}

export function wordPosition(words: ReadingWords, index: number): WordPosition {
  const token = words.tokens[index]
  return token ? {index: token.legacyIndex, textOffset: token.start} : {index: 0}
}

export function isSentenceEnd(word: string, next?: string) {
  const clean = word.replace(closingQuotes, '').replace(openingQuotes, '')
  if (!/[.!?…。！？]$/u.test(clean)) return false
  if (!next) return true
  if (nonterminalTitles.has(clean.toLowerCase()) || /^\p{L}\.$/u.test(clean)) return false
  if (/(?:\.{2,}|…)$/.test(clean) && /^\p{Ll}/u.test(next.replace(openingQuotes, ''))) return false
  return !initialism.test(clean) || /^\p{Lu}/u.test(next.replace(openingQuotes, ''))
}
