import { cached } from './storage'

type PartialBook = {edition: string; digest: string; total: number; bytes: Blob}
type FetchPart = (start: number, end: number) => Promise<Response>
type Progress = (received: number, total: number) => void
const CHUNK = 256 * 1024
const MAX_BYTES = 30 * 1024 * 1024

async function readBlock(response: Response, start: number, total: number, limit: number, signal?: AbortSignal, progress?: Progress) {
  const reader = response.body?.getReader()
  const chunks: BlobPart[] = []
  let size = 0
  progress?.(start,total)
  if (!reader) {
    const blob = new Blob([await response.arrayBuffer()])
    if (blob.size > limit) throw new Error('Book response exceeded its expected size.')
    progress?.(start + blob.size,total || blob.size)
    return blob
  }
  try {
    while (true) {
      signal?.throwIfAborted()
      const {done,value} = await reader.read()
      if (done) break
      size += value.byteLength
      if (size > limit) {
        await reader.cancel()
        throw new Error('Book response exceeded its expected size.')
      }
      chunks.push(new Uint8Array(value))
      progress?.(start + size,total)
    }
  } finally { reader.releaseLock() }
  return new Blob(chunks)
}

export async function transferBook(key: string, fetchPart: FetchPart, signal?: AbortSignal, progress?: Progress) {
  let partial = await cached.read<PartialBook | undefined>(key).catch(() => undefined)
  // Retain checkpoints less frequently as the cumulative Blob grows. A locked store
  // can fail every transaction; one failure is enough for this transfer.
  let checkpointAt = partial?.bytes.size ?? 0
  let checkpointAvailable = true
  let attempts = 0
  if (partial) progress?.(partial.bytes.size,partial.total)
  while (true) {
    signal?.throwIfAborted()
    const start = partial?.bytes.size ?? 0
    if (partial && start === partial.total) break
    try {
      const response = await fetchPart(start, start + CHUNK - 1)
      const edition = response.headers.get('X-FlowRead-Edition') ?? ''
      const digest = response.headers.get('X-Wordperch-Digest') ?? edition
      if (response.status === 200) {
        const length = Number(response.headers.get('Content-Length')) || 0
        const block = await readBlock(response,0,length,MAX_BYTES,signal,progress)
        progress?.(block.size,block.size)
        partial = {edition,digest,total:block.size,bytes:block}
        break
      }
      const range = /^bytes (\d+)-(\d+)\/(\d+)$/.exec(response.headers.get('Content-Range') ?? '')
      if (response.status !== 206 || !range || +range[1] !== start || +range[2] < start ||
        +range[3] > MAX_BYTES || +range[2] >= +range[3] || +range[2] - start >= CHUNK)
        throw new Error('Incomplete response from the library.')
      const total = +range[3]
      if (partial && (edition !== partial.edition || digest !== partial.digest || total !== partial.total)) {
        await response.body?.cancel()
        partial = undefined
        checkpointAt=0
        await cached.remove(key).catch(() => {})
        continue
      }
      const expected = +range[2] - start + 1
      const block = await readBlock(response,start,total,expected,signal,progress)
      if (block.size !== expected) throw new Error('Incomplete response from the library.')
      partial = {edition,digest,total,bytes:new Blob(partial ? [partial.bytes,block] : [block])}
      attempts = 0
      const interval=Math.max(CHUNK,Math.min(2*1024*1024,checkpointAt/4))
      if(checkpointAvailable && (partial.bytes.size-checkpointAt>=interval || partial.bytes.size===total)){
        try {await cached.write(key,partial);checkpointAt=partial.bytes.size}
        catch {checkpointAvailable=false}
      }
    } catch (error) {
      signal?.throwIfAborted()
      const status = (error as {status?: number})?.status
      if (status === 416 && partial) { partial = undefined; checkpointAt=0; await cached.remove(key).catch(() => {}); continue }
      if (++attempts >= 3 || (status && status < 500 && status !== 408 && status !== 429)) throw error
      await new Promise(resolve => setTimeout(resolve, attempts * 350))
    }
  }
  const bytes = await partial.bytes.arrayBuffer()
  const hash = new Uint8Array(await crypto.subtle.digest('SHA-256', bytes))
  if (Array.from(hash, b => b.toString(16).padStart(2,'0')).join('') !== partial.digest) {
    await cached.remove(key).catch(() => {})
    throw new Error('The downloaded book did not match the gateway copy. Select it to retry.')
  }
  return {bytes,edition:partial.edition}
}
