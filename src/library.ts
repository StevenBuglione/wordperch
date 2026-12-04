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
  addedAt: number
  updatedAt: number
  lastOpenedAt?: number
  progress: BookProgress
}

export type BookInput = Pick<Book, 'title' | 'author' | 'originalFilename' | 'text' | 'kavitaId' | 'source' | 'edition' | 'contents' | 'spines' | 'headings'> & { chapters?: BookChapter[] }
export type LibraryStore = { get(id: string): Promise<Book | undefined>; put(book: Book): Promise<void>; list(): Promise<Book[]>; delete(id: string): Promise<void> }

export const kavitaBookId = (source: string | undefined, id: string) => `kavita:${source}:${id}`

export function bookFromInput(id: string, input: BookInput, saved?: Book): Book {
  const now = Date.now()
  const prior = saved?.edition === input.edition ? saved : undefined
  return {
    ...input,
    id,
    chapters: input.chapters ?? prior?.chapters ?? [],
    totalWords: wordCount(input.text),
    addedAt: prior?.addedAt ?? now,
    updatedAt: now,
    lastOpenedAt: prior?.lastOpenedAt,
    progress: prior?.progress ?? {snapshot: '', index: 0, wpm: 200, complete: false},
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
  return {
    add(input: BookInput): Promise<Book> {
      return mutate(async () => {
        const id = input.kavitaId ? kavitaBookId(input.source, input.kavitaId) : await contentId(input.text)
        const book = bookFromInput(id, input, await backend.get(id))
        await backend.put(book)
        return book
      })
    },
    async list() {
      await mutationQueue
      return (await backend.list()).map(normalizeBook).sort((a, b) => b.updatedAt - a.updatedAt)
    },
    async get(id: string) {
      await mutationQueue
      const book = await backend.get(id)
      return book ? normalizeBook(book) : undefined
    },
    updateProgress(id: string, progress: BookProgress) {
      return mutate(async () => {
        const book = await backend.get(id)
        if (!book) throw new Error(`Book not found: ${id}`)
        const updated = { ...book, progress, updatedAt: Date.now() }
        await backend.put(updated)
        return updated
      })
    },
    markOpened(id: string) {
      return mutate(async () => {
        const book = await backend.get(id)
        if (book) await backend.put({...book, lastOpenedAt: Date.now()})
      })
    },
    updateLayout(id: string, input: BookInput) {
      return mutate(async () => {
        const book = await backend.get(id)
        if (!book || book.edition !== input.edition || book.text !== input.text || !input.chapters) return
        const updated = {...book, chapters: input.chapters, contents: input.contents, spines: input.spines, headings: input.headings}
        await backend.put(updated)
        return updated
      })
    },
    delete(id: string) {
      return mutate(() => backend.delete(id))
    },
  }
}

function normalizeBook(book: Book): Book {
  return { ...book, chapters: book.chapters ?? [] }
}
function wordCount(text: string) { return text.trim() ? text.trim().split(/\s+/).length : 0 }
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
  const open = () => new Promise<IDBDatabase>((resolve, reject) => {
    const request = indexedDB.open('pace-reader-library', 1)
    request.onupgradeneeded = () => request.result.createObjectStore('books', { keyPath: 'id' })
    request.onsuccess = () => resolve(request.result)
    request.onerror = () => reject(request.error)
  })
  const run = async <T>(mode: IDBTransactionMode, operation: (store: IDBObjectStore) => IDBRequest) => {
    const db = await open()
    return new Promise<T>((resolve, reject) => {
      const transaction = db.transaction('books', mode)
      const request = operation(transaction.objectStore('books'))
      let result: T
      request.onsuccess = () => { result = request.result as T }
      transaction.oncomplete = () => { db.close(); resolve(result) }
      transaction.onerror = () => { db.close(); reject(transaction.error ?? request.error) }
      transaction.onabort = () => { db.close(); reject(transaction.error ?? new Error('Library transaction aborted')) }
    })
  }
  return {
    get: id => run<Book | undefined>('readonly', store => store.get(id)),
    list: () => run<Book[]>('readonly', store => store.getAll()),
    put: book => run('readwrite', store => store.put(book)).then(() => undefined),
    delete: id => run('readwrite', store => store.delete(id)).then(() => undefined),
  }
}
