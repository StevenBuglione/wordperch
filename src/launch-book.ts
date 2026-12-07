import { deflateSync, inflateSync, strFromU8, strToU8 } from 'fflate'
import type { Book } from './library'

const KEY = 'flowread.launch-book.v1'
const MAX_BYTES = 1_000_000

// IndexedDB can be slow to answer on a cold, locked WebView. Keep one compact
// copy of the last book so the glasses can open it while the library hydrates.
export function readLaunchBook(): Book | undefined {
  try {
    const saved = localStorage.getItem(KEY)
    if (!saved) return
    const bytes = Uint8Array.from(atob(saved), character => character.charCodeAt(0))
    return JSON.parse(strFromU8(inflateSync(bytes))) as Book
  } catch { /* Use IndexedDB if the launch copy is missing or corrupt. */ }
}

export function writeLaunchBook(book: Book) {
  try {
    const {cover: _cover, ...launchBook} = book
    const bytes = deflateSync(strToU8(JSON.stringify(launchBook)), {level: 1})
    if (bytes.length > MAX_BYTES) return
    let text = ''
    for (let offset = 0; offset < bytes.length; offset += 32768) {
      text += String.fromCharCode(...bytes.subarray(offset, offset + 32768))
    }
    localStorage.setItem(KEY, btoa(text))
  } catch { /* A full or unavailable launch cache leaves the IndexedDB copy usable. */ }
}
