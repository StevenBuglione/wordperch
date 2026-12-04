import type { CatalogEntry } from './kavita'
import type { Book } from './library'

export type ShelfScope = 'all' | 'recent' | 'downloaded'
export type ShelfSort = 'title' | 'author' | 'recent'
type ShelfItem = {entry: CatalogEntry; book?: Book}
export const shelfLabels: Record<ShelfScope, string> = {all: 'All books', recent: 'History', downloaded: 'Downloaded'}
const alphabet = new Intl.Collator(undefined, {numeric: true, sensitivity: 'base'})

function displayTitle(title: string) {
  const cleaned = title.trim().replace(/^[◐◑◒◓◔◕○●◯◉◌◍]\s+/u, '')
  const divider = cleaned.lastIndexOf(' - ')
  if (divider < 0) return cleaned
  const series = cleaned.slice(0, divider)
  const volume = cleaned.slice(divider + 3)
  return alphabet.compare(series, volume) === 0 ? volume : cleaned
}

export function shelfItems(catalog: CatalogEntry[], books: Book[], source?: string): ShelfItem[] {
  const downloaded = new Map(books.filter(book => book.source === source && book.kavitaId).map(book => [book.kavitaId, book]))
  const localIDs = new Set<string>()
  const shelf: ShelfItem[] = catalog.map(entry => {
    const book = downloaded.get(entry.id)
    if (book) localIDs.add(book.id)
    return {entry: {...entry, title: displayTitle(entry.title)}, book}
  })
  for (const book of books) {
    if (!localIDs.has(book.id)) shelf.push({entry: {id: book.id, title: book.title, author: book.author, cover: false}, book})
  }
  return shelf
}

function opened(item: ShelfItem) {
  return item.book?.lastOpenedAt ?? item.book?.progress.savedAt ?? (item.book?.progress.index ? item.book.updatedAt : 0)
}

export function viewShelf(items: ShelfItem[], scope: ShelfScope, sort: ShelfSort, query = '') {
  const terms = query.toLocaleLowerCase().trim().split(/\s+/).filter(Boolean)
  return items.filter(item => {
    if ((scope === 'recent' && !opened(item)) || (scope === 'downloaded' && !item.book)) return false
    const haystack = `${item.entry.title} ${item.entry.author}`.toLocaleLowerCase()
    return terms.every(term => haystack.includes(term))
  }).sort((a, b) => {
    const title = alphabet.compare(a.entry.title, b.entry.title)
    if (scope === 'recent' || sort === 'recent') return opened(b) - opened(a) || title
    if (sort === 'author') return alphabet.compare(a.entry.author, b.entry.author) || title
    return title
  })
}

function wordsForSearch(value: string) {
  return value.normalize('NFKD').toLowerCase().replace(/\p{M}/gu, '').match(/[\p{L}\p{N}]+/gu) ?? []
}

function nearWord(a: string, b: string) {
  if (a === b) return true
  if (Math.min(a.length, b.length) < 5 || Math.abs(a.length - b.length) > 1) return false
  let i = 0
  let j = 0
  let edits = 0
  while (i < a.length && j < b.length) {
    if (a[i] === b[j]) { i += 1; j += 1; continue }
    if (++edits > 1) return false
    if (a.length >= b.length) i += 1
    if (b.length >= a.length) j += 1
  }
  return edits + a.length - i + b.length - j <= 1
}

export function matchSpokenBooks(items: ShelfItem[], transcript: string) {
  const spoken = wordsForSearch(transcript.replace(/^\s*(?:please\s+)?(?:search for|find|open|look up)\s+/i, ''))
  const significant = spoken.filter(word => !['a', 'an', 'the', 'by', 'of', 'and', 'for'].includes(word))
  if (!spoken.length) return []
  const phrase = spoken.join(' ')
  return items.map(item => {
    const title = wordsForSearch(item.entry.title)
    const author = wordsForSearch(item.entry.author)
    const exact = title.join(' ') === phrase ? 30 : title.join(' ').includes(phrase) ? 24 : author.join(' ').includes(phrase) ? 18 : 0
    const titleMatches = significant.filter(word => title.some(candidate => nearWord(word, candidate))).length
    const matched = significant.filter(word => [...title, ...author].some(candidate => nearWord(word, candidate))).length
    const partial = matched >= Math.max(1, Math.ceil(significant.length * 0.6)) ? (matched * 10 + titleMatches) / significant.length : 0
    return {item, score: exact || partial}
  }).filter(result => result.score > 0).sort((a, b) => b.score - a.score || alphabet.compare(a.item.entry.title, b.item.entry.title))
    .slice(0, 12).map(result => result.item)
}
