import { bookInputFromEpub } from './import-book'
import { parseEpub } from './epub'
import type { Book, BookInput } from './library'
import type { WordPosition } from './words'

export type Connection = {url: string; accessKey?: string}
export type CatalogEntry = {id: string; title: string; author: string; cover: boolean}
export type Locator = WordPosition & {
  id: string; edition: string; spine: number; fraction: number;
  wpm: number; savedAt: number; complete?: boolean; kavitaSynced?: boolean;
  title?: string; chapter?: string;
}
export type Mirror = WordPosition & {
  id: string; edition: string; wpm: number; active: boolean; playing: boolean; time: string; sentWpm?: number
  displayBuild?: string; displayError?: string
}
export type GatewayProgress = {exact: Locator | null; kavita: {spine: number; timestamp: number | string; device?: string} | null}

export class GatewayError extends Error {
  constructor(message: string, readonly status: number, readonly conflict?: Locator) {
    super(message)
  }
}

export class Gateway {
  readonly url: string
  private readonly accessKey?: string
  constructor(connection: Connection) {
    const endpoint = new URL(connection.url)
    const localDevelopment = endpoint.protocol === 'http:' && ['localhost', '127.0.0.1'].includes(endpoint.hostname)
    if (endpoint.protocol !== 'https:' && !localDevelopment) {
      throw new Error('Use the private HTTPS address for your library.')
    }
    if (endpoint.username || endpoint.password || endpoint.search || endpoint.hash) throw new Error('Use the library address only.')
    this.url = endpoint.href.replace(/\/$/, '')
    this.accessKey = connection.accessKey
  }

  private async request(path: string, body?: object, timeout = 15000, signal?: AbortSignal) {
    const cancellation = AbortSignal.timeout(timeout)
    const audio = body instanceof ArrayBuffer
    const headers = new Headers()
    if (body) headers.set('Content-Type', audio ? 'application/octet-stream' : 'application/json')
    if (this.accessKey) headers.set('Authorization', 'Bearer ' + this.accessKey)
    const response = await fetch(this.url + path, {
      method: body ? 'POST' : 'GET',
      headers,
      body: audio ? body : body ? JSON.stringify(body) : undefined,
      signal: signal ? AbortSignal.any([signal, cancellation]) : cancellation,
      credentials: 'omit', redirect: 'error',
    })
    if (!response.ok) {
      const {error, exact} = await response.json().catch(() => ({}))
      throw new GatewayError(error ?? (response.status === 401 ? 'Check your gateway access key.' : 'Could not reach the library.'), response.status, exact)
    }
    return response
  }

  async library() {
    return await (await this.request('/library', undefined, 12000)).json() as CatalogEntry[]
  }

  async voiceQuery(audio: ArrayBuffer, signal: AbortSignal) {
    const response = await this.request('/voice-search', audio, 27000, signal)
    return (await response.json() as {query: string}).query.trim()
  }

  async book(entry: CatalogEntry, signal?: AbortSignal): Promise<BookInput> {
    const response = await this.request(`/books/${encodeURIComponent(entry.id)}`, undefined, 45000, signal)
    const data = await response.arrayBuffer()
    const edition = response.headers.get('X-FlowRead-Edition') ?? ''
    const hash = await crypto.subtle.digest('SHA-256', data)
    const actual = Array.from(new Uint8Array(hash), byte => byte.toString(16).padStart(2, '0')).join('')
    if (actual !== edition) throw new Error('Download verification failed. Try opening the book again.')
    return {...bookInputFromEpub(parseEpub(data), `${entry.title}.epub`),
      kavitaId: entry.id, source: this.url, edition}
  }

  async cover(id: string) {
    return await (await this.request('/covers/' + encodeURIComponent(id))).blob()
  }

  async position(book: Book): Promise<GatewayProgress> {
    return await (await this.request('/progress/' + encodeURIComponent(book.kavitaId!), undefined, 3500)).json()
  }

  async recentPosition(): Promise<Locator | undefined> {
    const response = await this.request('/resume', undefined, 8000)
    if (response.status !== 204) return await response.json() as Locator
  }

  async checkpoint(locator: Locator): Promise<Locator> {
    return await (await this.request('/progress/' + encodeURIComponent(locator.id), locator)).json()
  }

  async sendMirror(frame: Omit<Mirror, 'time'>) {
    await this.request('/session', frame, 1800)
  }

  async mirror(after: string, signal: AbortSignal): Promise<Mirror | null> {
    const response = await this.request('/session?after=' + encodeURIComponent(after), undefined, 10000, signal)
    return response.status === 204 ? null : await response.json()
  }
}
