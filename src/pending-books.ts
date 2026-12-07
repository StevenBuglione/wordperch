import { deflateSync, inflateSync, strFromU8, strToU8 } from 'fflate'
import type { Book } from './library'

const prefix = 'wordperch.pending-epub.v1:'
function encode(bytes: Uint8Array) {
  let binary = ''
  for (let i = 0; i < bytes.length; i += 32768) binary += String.fromCharCode(...bytes.subarray(i,i + 32768))
  return btoa(binary)
}
const decode = (value: string) => Uint8Array.from(atob(value), ch => ch.charCodeAt(0))

// The iOS WebView may refuse all IndexedDB transactions while the screen is locked.
// Store the reading copy independently until its ordinary library transaction commits.
export async function keepPendingBook(book: Book) {
  const {cover,...content} = book
  const packed = {content, cover:cover && cover.size<=256*1024 ? {type:cover.type,data:encode(new Uint8Array(await cover.arrayBuffer()))} : undefined}
  const body = encode(deflateSync(strToU8(JSON.stringify(packed)), {level:1}))
  localStorage.setItem(prefix + book.id, body)
}

export function pendingBooks(source?: string): Book[] {
  const books: Book[] = []
  try {
    for (let i = 0; i < localStorage.length; i++) {
      const key = localStorage.key(i)
      if (!key?.startsWith(prefix)) continue
      try {
        const {content,cover} = JSON.parse(strFromU8(inflateSync(decode(localStorage.getItem(key)!))))
        if (source && content.source === source && content.id && content.text) {
          books.push({...content,cover:cover ? new Blob([decode(cover.data)],{type:cover.type}) : undefined})
        }
      } catch { /* Other saved books are independent. */ }
    }
  } catch { /* The latest launch copy and the library can still open the reader. */ }
  return books
}
export function forgetPendingBook(book: Book) { try {localStorage.removeItem(prefix + book.id)} catch { /* Retry reconciliation on launch. */ } }
