import { indexedStore } from '../../src/indexed-store'
import type { CheckpointResult } from './checkpoint-client'
import type { OpenSection } from './reading-blocks'
import type { components } from './setup.generated'

type Reader = components['schemas']['Reader']
type Copy = components['schemas']['ReadingCopy']
type Checkpoint = components['schemas']['Checkpoint']
export type OfflineBook = {
  bookId: string
  copy: Copy & {sections: OpenSection[]}
  sections: string[]
  checkpoint?: Checkpoint
  pending?: PendingCheckpoint
  conflict?: boolean
  revoked?: boolean
}

export type PendingCheckpoint = { id: string; href: string; offset: number; base?: number }
type OfflineProfile = {reader: Reader; expires: number; books: OfflineBook[]; speed?: number}
const access = indexedStore('wordperch-v2-offline', 'profiles')
const leaseDuration = 8 * 60 * 60 * 1000
const maxBooks = 12
const maxTextUnits = 12 * 1024 * 1024

async function record(api: URL): Promise<OfflineProfile | undefined> {
  return await access('readonly', store => store.get(api.href)) as OfflineProfile | undefined
}

async function read(api: URL): Promise<OfflineProfile | undefined> {
  const found = await record(api)
  return found && found.expires > Date.now() ? found : undefined
}

function change(api: URL, update: (current?: OfflineProfile) => OfflineProfile | undefined, includeExpired = false) {
  let error: unknown
  return access('readwrite', store => {
    error = undefined
    const request = store.get(api.href)
    request.onsuccess = () => {
      try {
        const current = request.result as OfflineProfile | undefined
        const next = update(current && (includeExpired || current.expires > Date.now()) ? current : undefined)
        if (next) store.put(next, api.href)
      } catch (problem) {
        error = problem
      }
    }
    return request
  }).then(() => {
    if (error) throw error
  })
}

export async function cachedReaderLease(api: URL): Promise<{reader: Reader; expires: number} | undefined> {
  const profile = await record(api)
  return profile && {reader: profile.reader, expires: profile.expires}
}

export function rememberReader(api: URL, reader: Reader) {
  return change(api, current => ({
    reader, expires: current?.reader.id === reader.id ? current.expires : Date.now() + leaseDuration,
    books: current?.reader.id === reader.id ? current.books : [],
    speed: current?.reader.id === reader.id ? current.speed : undefined,
  }), true)
}

export async function savedReadingSpeed(api: URL, reader: Reader): Promise<number | undefined> {
  const profile = await read(api)
  return profile?.reader.id === reader.id ? profile.speed : undefined
}

export function saveReadingSpeed(api: URL, reader: Reader, speed: number) {
  return change(api, current => {
    if (current?.reader.id !== reader.id) throw new Error('Reader profile unavailable')
    return {...current, speed}
  })
}

export function renewOfflineLease(api: URL, reader: Reader) {
  return change(api, current => current?.reader.id === reader.id
    ? {...current, expires: Date.now() + leaseDuration} : undefined, true)
}

export async function savedBooks(api: URL, reader: Reader, revalidating = false): Promise<OfflineBook[]> {
  const profile = await (revalidating ? record(api) : read(api))
  return profile?.reader.id === reader.id ? profile.books.filter(book => revalidating || !book.revoked) : []
}

export async function removeOfflineReader(api: URL) {
  await access('readwrite', store => store.delete(api.href))
}

export function revokeOfflineEdition(api: URL, reader: Reader, edition: string) {
  return change(api, current => {
    if (!current || current.reader.id !== reader.id) return undefined
    return {...current, books: current.books.flatMap(book => {
      if (book.copy.editionId !== edition) return [book]
      if (!book.pending) return []
      return [{...book, sections: [], revoked: true}]
    })}
  }, true)
}

export function saveOfflineBook(api: URL, reader: Reader, book: OfflineBook) {
  return change(api, current => {
    if (!current || current.reader.id !== reader.id) throw new Error('Reader lease expired')
    const previous = current.books.find(item => item.copy.editionId === book.copy.editionId)
    const books = current.books.filter(item => item.copy.editionId !== book.copy.editionId)
    books.push(previous?.revoked && previous.pending && !book.pending
      ? {...book, pending: previous.pending, conflict: previous.conflict}
      : book)
    const units = books.reduce((total, item) => total + item.sections.reduce((length, section) => length + section.length, 0), 0)
    if (books.length > maxBooks || units > maxTextUnits) throw new Error('Offline library limit reached')
    return {...current, books}
  })
}

export function applyCheckpointResult(api: URL, reader: Reader, edition: string, operation: string, result: CheckpointResult) {
  if (result.kind === 'retry') return Promise.resolve()
  return change(api, current => {
    if (!current || current.reader.id !== reader.id) return undefined
    return {
      ...current, books: current.books.map(book => {
        if (book.copy.editionId !== edition || book.pending?.id !== operation) return book
        if (result.kind === 'saved') return {...book, checkpoint: result.current, pending: undefined, conflict: false}
        return {...book, checkpoint: result.current, conflict: true}
      }),
    }
  }, true)
}
