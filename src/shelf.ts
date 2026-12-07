import type { CatalogEntry } from './kavita'
import type { Book } from './library'

export type ShelfScope = 'all' | 'recent' | 'downloaded'
export type ShelfSort = 'title' | 'author' | 'recent'
export type ShelfItem = {entry: CatalogEntry; book?: Book; remote?: boolean}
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
  const items: ShelfItem[] = catalog.map(entry => ({
    entry: {...entry, title: displayTitle(entry.title)}, book: downloaded.get(entry.id), remote: true,
  }))
  const linked = new Set(items.map(item => item.book?.id))
  for (const book of books) {
    if (!linked.has(book.id)) items.push({entry: {id: book.id, title: displayTitle(book.title), author: book.author, authors: book.authors, genres: book.genres, cover: false}, book})
  }

  // Catalog listings may match a saved EPUB before we have the remote EPUB bytes.
  // Group them for browsing while keeping the stored editions and their bookmarks separate.
  const metadata = items.map(item => ({item, title: wordsForSearch(item.entry.title).join(' '),
    author: wordsForSearch(item.entry.author).sort().join(' ')}))
  const authorsByTitle = new Map<string, Set<string>>()
  for (const {title, author} of metadata) {
    if (!author) continue
    const authors = authorsByTitle.get(title) ?? new Set<string>()
    authors.add(author)
    authorsByTitle.set(title, authors)
  }
  const byTitle = new Map<string, ShelfItem[]>()
  for (const {item, title, author} of metadata) {
    const authors = authorsByTitle.get(title)
    const name = author || (authors?.size === 1 ? [...authors][0] : '')
    const key = title && title !== 'untitled' ? `${title}\n${name}` : item.entry.id
    const group = byTitle.get(key) ?? []
    group.push(item)
    byTitle.set(key, group)
  }

  const groups = [...byTitle.values()].map(group => {
    const saved = group.filter(item => item.book).sort((a, b) => opened(b) - opened(a) || Number(!!b.remote) - Number(!!a.remote))[0]
    const listing = saved?.remote ? saved : group.find(item => item.remote && item.entry.cover) ?? group.find(item => item.remote)
    return {entry: (listing ?? saved ?? group[0]).entry, book: saved?.book, remote: !!listing}
  }).sort((a, b) => opened(b) - opened(a) || Number(b.remote) - Number(a.remote))
  const representedText = new Set<string>()
  return groups.filter(({book}) => {
    if (!book) return true
    if (representedText.has(book.text)) return false
    representedText.add(book.text)
    return true
  })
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

export function exactSpokenBooks(items: ShelfItem[], transcript: string) {
  const query = wordsForSearch(transcript).join(' ')
  if (!query) return []
  return items.filter(({entry}) => {
    const title = wordsForSearch(entry.title).join(' ')
    const author = wordsForSearch(entry.author).join(' ')
    return title === query || (author && `${title} by ${author}` === query)
  })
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

// A short, confident phonetic match still needs confirmation. The recognizer
// can turn a title such as Dune into the common word "down".
function sound(value:string) {
  return value.replace(/^kn/,'n').replace(/ph/g,'f').replace(/th/g,'t')
    .replace(/c(?=[eiy])/g,'s').replace(/c|q/g,'k').replace(/(?:[aeiouyw]+|h)/g,'')
    .replace(/(.)\1+/g,'$1')
}

export function matchSpokenBooks(items: ShelfItem[], transcript: string, options:{spoken?:boolean} = {}) {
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
    const phonetic = options.spoken && significant.length === 1 && title.length === 1 && significant[0].length >= 4
      && sound(significant[0]).length >= 2 && sound(significant[0]) === sound(title[0]) ? 8 : 0
    return {item, score: exact || partial || phonetic}
  }).filter(result => result.score > 0).sort((a, b) => b.score - a.score || alphabet.compare(a.item.entry.title, b.item.entry.title))
    .slice(0, 12).map(result => result.item)
}
