import { indexedStore } from './indexed-store'
import type { ContentsEntry, SpineStart } from './epub'
import type { WordPosition } from './words'

export type BookProgress = WordPosition & {
  snapshot: string
  wpm: number
  complete: boolean
  savedAt?: number
}

export type BookChapter = {
  title: string
  startIndex: number
  wordCount: number
  frontMatter: boolean
  spineIndex?: number
}

export type Book = {
  id: string
  title: string
  author: string
  authors?: string[]
  genres?: string[]
  originalFilename: string
  text: string
  chapters: BookChapter[]
  contents?: ContentsEntry[]
  spines?: SpineStart[]
  headings?: number[]
  totalWords: number
  kavitaId?: string
  source?: string
  edition?: string
  cover?: Blob
  aliases?: string[]
  addedAt: number
  updatedAt: number
  lastOpenedAt?: number
  progress: BookProgress
}

export type BookInput = Pick<Book, 'title' | 'author' | 'authors' | 'genres' | 'originalFilename' | 'text' | 'kavitaId' | 'source' | 'edition' | 'contents' | 'spines' | 'headings' | 'cover'> & { chapters?: BookChapter[] }
export type LibraryStore = { get(id: string): Promise<Book | undefined>; put(book: Book): Promise<void>; list(): Promise<Book[]>; withText?(text:string):Promise<Book[]>; delete(id: string): Promise<void>; merge?(book: Book, duplicates: string[]): Promise<void> }

export const kavitaBookId = (source: string | undefined, id: string) => `kavita:${source}:${id}`
export const matchesBookId = (book: Book, id: string) => book.id === id || Boolean(book.aliases?.includes(id))

export function bookFromInput(id: string, input: BookInput, saved?: Book): Book {
  const now = Date.now()
  const prior = saved?.edition === input.edition ? saved : undefined
  return {
    ...input,
    id,
    cover: input.cover ?? prior?.cover,
    aliases: prior?.aliases,
    chapters: input.chapters ?? prior?.chapters ?? [],
    totalWords: wordCount(input.text),
    addedAt: prior?.addedAt ?? now,
    updatedAt: now,
    lastOpenedAt: prior?.lastOpenedAt,
    progress: prior?.progress ?? {snapshot: '', index: 0, wpm: 200, complete: false},
  }
}

const progressTime = (book: Book) => book.progress.savedAt ??
  (book.progress.snapshot || book.progress.index || book.progress.complete ? book.updatedAt : 0)

function mergeCopies(remote: Book, local: Book): Book {
  return {
    ...remote,
    cover: remote.cover ?? local.cover,
    addedAt: Math.min(remote.addedAt, local.addedAt),
    updatedAt: Math.max(remote.updatedAt, local.updatedAt),
    lastOpenedAt: Math.max(remote.lastOpenedAt ?? 0, local.lastOpenedAt ?? 0) || undefined,
    progress: progressTime(local) > progressTime(remote) ? local.progress : remote.progress,
    aliases: [...new Set([...(remote.aliases ?? []), local.id, ...(local.aliases ?? [])])],
  }
}

export async function contentId(text: string): Promise<string> {
  if (globalThis.crypto?.subtle) {
    const bytes = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(text))
    return [...new Uint8Array(bytes)].map(x => x.toString(16).padStart(2, '0')).join('')
  }
  let hash = 2166136261
  for (const byte of new TextEncoder().encode(text)) hash = Math.imul(hash ^ byte, 16777619)
  return `fnv-${(hash >>> 0).toString(16).padStart(8, '0')}`
}

export function createLibrary(store?: LibraryStore) {
  const backend = store ?? (typeof indexedDB !== 'undefined' ? indexedDbStore() : memoryStore())
  let mutationQueue: Promise<unknown> = Promise.resolve()
  const mutate = <T>(operation: () => Promise<T>) => {
    const pending = mutationQueue.then(operation, operation)
    mutationQueue = pending.then(() => undefined, () => undefined)
    return pending
  }
  const find = async (id: string) => await backend.get(id) ?? (await backend.list()).find(book => matchesBookId(book, id))
  async function saveMerged(book: Book, duplicates: string[]) {
    if (!duplicates.length) return backend.put(book)
    if (backend.merge) return backend.merge(book, duplicates)
    await backend.put(book)
    for (const id of duplicates) await backend.delete(id)
  }
  return {
    add(input: BookInput): Promise<Book> {
      return mutate(async () => {
        const id = input.kavitaId ? kavitaBookId(input.source, input.kavitaId) : await contentId(input.text)
        const sameText = backend.withText ? await backend.withText(input.text) : (await backend.list()).filter(book => book.text === input.text)
        const previous = await backend.get(id)
        let book = bookFromInput(id, input, previous)
        if (input.kavitaId) {
          const localCopies = sameText.filter(candidate => !candidate.kavitaId)
          book = localCopies.reduce(mergeCopies, book)
          await saveMerged(book, localCopies.map(copy => copy.id))
        } else {
          const remote = sameText.find(candidate => candidate.kavitaId)
          if (remote) {
            book = mergeCopies(remote, book)
            await saveMerged(book, previous ? [previous.id] : [])
          } else await backend.put(book)
        }
        return book
      })
    },
    list() {
      return mutate(async () => {
        const records = (await backend.list()).map(normalizeBook)
        const remoteByText = new Map(records.filter(book => book.kavitaId).map(book => [book.text, book]))
        const merged = new Map<string, Book>()
        const removed = new Set<string>()
        for (const local of records) {
          const remote = !local.kavitaId && remoteByText.get(local.text)
          if (!remote) continue
          const book = mergeCopies(merged.get(remote.id) ?? remote, local)
          await saveMerged(book, [local.id])
          merged.set(remote.id, book)
          removed.add(local.id)
        }
        return records.filter(book => !removed.has(book.id)).map(book => merged.get(book.id) ?? book)
          .sort((a, b) => b.updatedAt - a.updatedAt)
      })
    },
    async get(id: string) {
      await mutationQueue
      const book = await find(id)
      return book ? normalizeBook(book) : undefined
    },
    updateProgress(id: string, progress: BookProgress) {
      return mutate(async () => {
        const book = await find(id)
        if (!book) throw new Error(`Book not found: ${id}`)
        const updated = { ...book, progress, updatedAt: Date.now() }
        await backend.put(updated)
        return updated
      })
    },
    markOpened(id: string) {
      return mutate(async () => {
        const book = await find(id)
        if (book) await backend.put({...book, lastOpenedAt: Date.now()})
      })
    },
    updateLayout(id: string, input: BookInput) {
      return mutate(async () => {
        const book = await find(id)
        if (!book || book.edition !== input.edition || book.text !== input.text || !input.chapters) return
        const updated = {...book, chapters: input.chapters, contents: input.contents, spines: input.spines, headings: input.headings, cover: input.cover ?? book.cover}
        await backend.put(updated)
        return updated
      })
    },
    delete(id: string) {
      return mutate(async () => { const book = await find(id); if (book) await backend.delete(book.id) })
    },
  }
}

function normalizeBook(book: Book): Book {
  return { ...book, chapters: book.chapters ?? [] }
}
function wordCount(text: string) {
  const words=/\S+/g
  let count=0
  while(words.test(text))count++
  return count
}
function memoryStore(): LibraryStore {
  const data = new Map<string, Book>()
  return {
    get: async id => data.get(id),
    put: async book => { data.set(book.id, book) },
    list: async () => [...data.values()],
    delete: async id => { data.delete(id) },
  }
}
function indexedDbStore(): LibraryStore {
  const run = indexedStore('pace-reader-library', 'books', {keyPath: 'id'})
  return {
    async withText(text){
      const matches:Book[]=[]
      await run('readonly',store=>{
        // A cursor keeps only one candidate's EPUB in memory. Clear matches if the
        // store retries the transaction after a locked-phone storage interruption.
        matches.length=0
        const request=store.openCursor()
        request.onsuccess=()=>{
          const cursor=request.result
          if(!cursor)return
          if(cursor.value.text===text)matches.push(cursor.value)
          cursor.continue()
        }
        return request
      })
      return matches
    },
    get: id => run<Book | undefined>('readonly', store => store.get(id)),
    list: () => run<Book[]>('readonly', store => store.getAll()),
    put: book => run('readwrite', store => store.put(book)).then(() => undefined),
    merge: (book, duplicates) => run('readwrite', store => {
      for (const id of duplicates) store.delete(id)
      return store.put(book)
    }).then(() => undefined),
    delete: id => run('readwrite', store => store.delete(id)).then(() => undefined),
  }
}
