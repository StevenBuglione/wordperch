import {afterEach, expect, it, vi} from 'vitest'
import {bookFromInput} from './library'
import {forgetPendingBook, keepPendingBook, pendingBooks} from './pending-books'

afterEach(() => vi.unstubAllGlobals())

it('keeps the text, cover and edition independently until the library commits', async () => {
  const storage = new Map<string,string>()
  vi.stubGlobal('localStorage', {
    get length() { return storage.size },
    key: (i:number) => [...storage.keys()][i],
    getItem: (key:string) => storage.get(key) ?? null,
    setItem: (key:string,value:string) => { storage.set(key,value) },
    removeItem: (key:string) => { storage.delete(key) },
  })
  const source = 'https://private.example/wordperch'
  const original = bookFromInput('book-84',{title:'A chapter',author:'Reader',originalFilename:'test.epub',
    text:'One small chapter.',source,edition:'original-sha',kavitaId:'84',cover:new Blob(['cover'],{type:'image/png'})})
  await keepPendingBook(original)
  expect(pendingBooks('https://another.example/wordperch')).toEqual([])
  const [recovered] = pendingBooks(source)
  expect(recovered.edition).toBe(original.edition)
  expect(recovered.text).toBe(original.text)
  expect(recovered.cover?.type).toBe('image/png')
  expect(await recovered.cover?.text()).toBe('cover')
  forgetPendingBook(recovered)
  expect(pendingBooks(source)).toEqual([])
})
