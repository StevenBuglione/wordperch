import { expect, it, vi } from 'vitest'
import { transferBook } from './book-transfer'

const {cache} = vi.hoisted(() => ({cache: new Map<string, unknown>()}))
vi.mock('./storage', () => ({cached:{
  read: async (key:string) => cache.get(key),
  write: async (key:string, value:unknown) => {cache.set(key,value)},
  remove: async (key:string) => {cache.delete(key)},
}}))

it('resumes an interrupted book and verifies all bytes before returning the original edition', async () => {
  const bytes = new Uint8Array(700000).fill(42)
  const digest = Buffer.from(await crypto.subtle.digest('SHA-256',bytes)).toString('hex')
  const offsets: number[] = []
  const controller = new AbortController()
  let interrupt = true
  async function fetchPart(start: number, requestedEnd: number) {
    offsets.push(start)
    if (interrupt && start > 0) {
      controller.abort()
      throw new TypeError('Network suspended')
    }
    const end = Math.min(requestedEnd, bytes.length - 1)
    return new Response(bytes.slice(start,end+1), {status:206,headers:{
      'Content-Range': 'bytes ' + start + '-' + end + '/' + bytes.length,
      'X-FlowRead-Edition': 'original-file-sha', 'X-Wordperch-Digest': digest,
    }})
  }
  await expect(transferBook('fixture',fetchPart,controller.signal)).rejects.toThrow()
  interrupt = false
  const book = await transferBook('fixture',fetchPart)
  expect(offsets).toEqual([0,262144,262144,524288])
  expect(book.edition).toBe('original-file-sha')
  expect(Buffer.from(book.bytes).equals(Buffer.from(bytes))).toBe(true)
})

it('reports actual bytes inside a range before the response or checkpoint finishes', async () => {
  const data = new Uint8Array([1,2,3,4])
  const digest = Buffer.from(await crypto.subtle.digest('SHA-256',data)).toString('hex')
  let finish!: () => void
  const waiting = new Promise<void>(resolve => {finish=resolve})
  const totals: number[][] = []
  const result = transferBook('stream',async () => new Response(new ReadableStream({
    async start(stream) {
      stream.enqueue(data.slice(0,2))
      await waiting
      stream.enqueue(data.slice(2))
      stream.close()
    },
  }), {status:206,headers:{'Content-Range':'bytes 0-3/4','X-FlowRead-Edition':digest}}),undefined,
  (received,total) => { totals.push([received,total]); if (received === 2) finish() })
  expect(new Uint8Array((await result).bytes)).toEqual(data)
  expect(totals).toEqual([[0,4],[2,4],[4,4]])
})
