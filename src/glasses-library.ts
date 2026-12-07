import { matchSpokenBooks, viewShelf, type ShelfItem } from './shelf'

type Facet = 'title' | 'author' | 'genre'
export type LibraryView = {kind: 'home' | 'browse' | 'recent' | 'downloaded'} | {kind: Facet; group?: string} | {kind: 'search'; query: string}
type Row = {key: string; label: string; view?: LibraryView; book?: ShelfItem; back?: true}
const labels = {home:'Your shelves',browse:'Browse books', title:'By title', author:'By author', genre:'By genre', recent:'Continue reading', downloaded:'Downloads', search:'Search results'}
const alphabet = new Intl.Collator(undefined, {numeric:true, sensitivity:'base'})
const keyFor = (label: string) => label.normalize('NFKC').trim().toLocaleLowerCase()

function memberships(item: ShelfItem, facet: Facet) {
  if (facet === 'title') {
    const first = item.entry.title.normalize('NFKD').match(/[\p{L}\p{N}]/u)?.[0] ?? ''
    return [/\p{L}/u.test(first) ? first.toLocaleUpperCase() : '#']
  }
  if (facet === 'genre') {
    const genres = [...(item.entry.genres ?? []), ...(item.book?.genres ?? [])].filter(name => name.trim())
    return genres.length ? genres : ['Uncategorized']
  }
  const authors = item.entry.authors?.length ? item.entry.authors : item.book?.authors
  return authors?.length ? authors : [item.entry.author || item.book?.author || 'Unknown author']
}

export function glassesLibrary(items: ShelfItem[], view: LibraryView) {
  let title: string = labels[view.kind]
  const rows: Row[] = []
  let empty = 'No books in this view'
  const folder = (label: string, next: LibraryView, key: string) => rows.push({key, label, view:next})
  const books = (entries: ShelfItem[]) => entries.forEach(book => rows.push({key:'book:' + book.entry.id, label:book.entry.title, book}))
  if (view.kind === 'home') {
    for (const kind of ['recent','browse','downloaded'] as const) folder(labels[kind],{kind},kind)
  } else if (view.kind === 'browse') {
    for (const kind of ['title','author','genre'] as const) folder(labels[kind],{kind},kind)
  } else {
    if (view.kind === 'search') {
      books(matchSpokenBooks(items,view.query))
      empty = 'No matching books'
    } else if (view.kind === 'recent' || view.kind === 'downloaded') {
      books(viewShelf(items,view.kind,'title'))
      empty = view.kind === 'recent' ? 'No reading history yet' : 'No downloaded books yet'
    } else if ('group' in view && view.group !== undefined) {
      const {kind, group} = view
      title = group
      books(viewShelf(items,'all','title').filter(item => memberships(item,kind).some(name => keyFor(name) === keyFor(group))))
    } else if (view.kind === 'title' || view.kind === 'author' || view.kind === 'genre') {
      const groups = new Map<string,string>()
      for (const item of items) for (const label of memberships(item,view.kind)) {
        const key = keyFor(label)
        if (key && !groups.has(key)) groups.set(key,label.trim())
      }
      for (const label of [...groups.values()].sort((a,b) => Number(a === 'Uncategorized' || a === 'Unknown author') - Number(b === 'Uncategorized' || b === 'Unknown author') || alphabet.compare(a,b)))
        folder(label,{kind:view.kind,group:label},'group:' + keyFor(label))
    }
  }
  return {title, rows, empty}
}
