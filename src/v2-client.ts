import type { CatalogEntry } from './kavita'

export interface V2Capabilities {
  status: string
  claimed?: boolean
  version?: string
  [key: string]: unknown
}

export interface V2ReaderProfile {
  id: string
  name: string
  role: 'reader' | 'owner'
}

export interface V2BookSummary {
  id: string
  title: string
  library: string
}

export interface V2ShelfPage {
  books: V2BookSummary[]
  libraries: string[]
  nextCursor?: string | null
}

export interface V2ReadingCopy {
  editionId: string
  title: string
  sourceSha256: string
  textVersion: string
}

export interface V2BlockDescriptor {
  id: string
  href: string
  spineIndex: number
  start: number
  end: number
  sha256: string
}

export interface V2Manifest {
  editionId: string
  sourceSha256: string
  textVersion: string
  blocks: V2BlockDescriptor[]
}

export interface V2Checkpoint {
  editionId: string
  href: string
  offset: number
  revision: number
}

export interface V2DisplayDevice {
  id: string
  name: string
}

export interface V2AssistantTurnRequest {
  query: string
  editionId?: string
  href?: string
  offset?: number
  screenRevision?: number
  targetDisplayId?: string
  pendingTurnId?: string
  temporaryChapterHref?: string
  assistantName?: string
  operationId?: string
}

export interface V2AssistantCitation {
  editionId: string
  href: string
  start: number
  end: number
  quote: string
}

export interface V2AssistantTurnResponse {
  turnId: string
  assistantName: string
  intent: string
  reply: string
  citations: V2AssistantCitation[]
  receipt?: {
    action: string
    appliedWpm?: number | null
    chosenSeriesId?: string | null
    chosenEditionId?: string | null
    chosenHref?: string | null
    cancelled?: boolean
  } | null
  pendingOptions: Array<{
    optionId: string
    ordinal: number
    label: string
    seriesId?: string | null
    editionId?: string | null
    href?: string | null
    requestedWpm?: number | null
  }>
  usedTemporaryChapter?: string | null
}

export interface V2NoteSearchHit {
  noteId: string
  editionId: string
  href: string
  question: string
  quote: string
  reflection: string
  revision: number
}

export interface V2DisplayPresentation {
  displayId: string
  editionId?: string | null
  revision: number
  componentKind: string
  title: string
  quote: string
  href: string
  start: number
  end: number
  draftText: string
  ackRevision: number
}

export class V2ClientError extends Error {
  constructor(
    message: string,
    readonly status: number,
    readonly code?: string,
    readonly conflict?: V2Checkpoint,
  ) {
    super(message)
  }
}

export function normalizeV2Origin(rawUrl: string): string {
  const parsed = new URL(rawUrl.trim())
  const loopback = parsed.protocol === 'http:' && (parsed.hostname === '127.0.0.1' || parsed.hostname === 'localhost')
  if (parsed.protocol !== 'https:' && !loopback) {
    throw new Error('WordPerch 2.0 requires HTTPS (or loopback HTTP for local development).')
  }
  if (parsed.username || parsed.password || parsed.search || parsed.hash) {
    throw new Error('Server address must not contain credentials, query parameters, or fragments.')
  }
  return parsed.href.replace(/\/$/, '')
}

export async function detectV2Server(rawUrl: string, fetchImpl: typeof fetch = fetch): Promise<V2Capabilities | null> {
  try {
    const base = normalizeV2Origin(rawUrl)
    const response = await fetchImpl(`${base}/api/v2/capabilities`, {
      method: 'GET',
      credentials: 'omit',
      redirect: 'error',
      signal: AbortSignal.timeout(5000),
    })
    if (!response.ok) return null
    const body = await response.json() as V2Capabilities
    return typeof body === 'object' && body !== null ? body : null
  } catch {
    return null
  }
}

export class WordPerchV2Client {
  readonly baseUrl: string
  private readonly fetchImpl: typeof fetch

  constructor(url: string, fetchImpl: typeof fetch = fetch) {
    this.baseUrl = normalizeV2Origin(url)
    this.fetchImpl = fetchImpl
  }

  private async request<T>(
    path: string,
    options: {
      method?: string
      body?: unknown
      headers?: Record<string, string>
      timeoutMs?: number
      signal?: AbortSignal
      allowEmpty?: boolean
    } = {},
  ): Promise<T> {
    const { method = options.body !== undefined ? 'POST' : 'GET', body, headers = {}, timeoutMs = 15000, signal, allowEmpty = false } = options
    const reqHeaders = new Headers(headers)
    if (body !== undefined) reqHeaders.set('Content-Type', 'application/json')
    const timeout = AbortSignal.timeout(timeoutMs)
    const response = await this.fetchImpl(`${this.baseUrl}/api/v2/${path}`, {
      method,
      headers: reqHeaders,
      body: body !== undefined ? JSON.stringify(body) : undefined,
      credentials: 'include',
      redirect: 'error',
      signal: signal ? AbortSignal.any([signal, timeout]) : timeout,
    })
    if (!response.ok) {
      const payload = await response.json().catch(() => ({})) as { code?: string; message?: string; current?: V2Checkpoint }
      throw new V2ClientError(
        payload.message || payload.code || `HTTP ${response.status}`,
        response.status,
        payload.code,
        payload.current,
      )
    }
    if (response.status === 204 || allowEmpty) return undefined as T
    return await response.json() as T
  }

  capabilities(signal?: AbortSignal): Promise<V2Capabilities> {
    return this.request('capabilities', { signal })
  }

  me(signal?: AbortSignal): Promise<V2ReaderProfile> {
    return this.request('me', { signal })
  }

  signInWithKavitaKey(key: string, invitation?: string): Promise<V2ReaderProfile> {
    return this.request('auth/kavita', {
      method: 'POST',
      body: invitation ? { key: key.trim(), invitation: invitation.trim() } : { key: key.trim() },
    })
  }

  signOut(): Promise<void> {
    return this.request('auth/logout', { method: 'POST', body: {}, allowEmpty: true })
  }

  listBooks(query = '', cursor?: string, signal?: AbortSignal): Promise<V2ShelfPage> {
    const params = new URLSearchParams()
    if (query.trim()) params.set('query', query.trim())
    if (cursor) params.set('cursor', cursor)
    const suffix = params.toString() ? `?${params.toString()}` : ''
    return this.request(`books${suffix}`, { signal })
  }

  coverUrl(bookId: string): string {
    return `${this.baseUrl}/api/v2/books/${encodeURIComponent(bookId)}/cover`
  }

  prepareBook(bookId: string, signal?: AbortSignal): Promise<V2ReadingCopy> {
    return this.request(`books/${encodeURIComponent(bookId)}/prepare`, { method: 'POST', body: {}, signal })
  }

  manifest(editionId: string, signal?: AbortSignal): Promise<V2Manifest> {
    return this.request(`editions/${encodeURIComponent(editionId)}/manifest`, { signal })
  }

  block(editionId: string, blockId: string, signal?: AbortSignal): Promise<{ text: string; descriptor: V2BlockDescriptor }> {
    return this.request(`editions/${encodeURIComponent(editionId)}/blocks/${encodeURIComponent(blockId)}`, { signal })
  }

  async downloadEpubRange(editionId: string, range?: string, signal?: AbortSignal): Promise<Response> {
    const headers = new Headers()
    if (range) headers.set('Range', range)
    const timeout = AbortSignal.timeout(45000)
    const response = await this.fetchImpl(`${this.baseUrl}/api/v2/editions/${encodeURIComponent(editionId)}/content`, {
      method: 'GET',
      headers,
      credentials: 'include',
      redirect: 'error',
      signal: signal ? AbortSignal.any([signal, timeout]) : timeout,
    })
    if (!response.ok && response.status !== 206) {
      throw new V2ClientError(`HTTP ${response.status}`, response.status)
    }
    return response
  }

  async listAllCatalogEntries(signal?: AbortSignal): Promise<CatalogEntry[]> {
    const entries: CatalogEntry[] = []
    let cursor: string | undefined
    while (true) {
      const page = await this.listBooks('', cursor, signal)
      for (const book of page.books) {
        entries.push({
          id: book.id,
          title: book.title,
          author: book.library,
          cover: true,
        })
      }
      if (!page.nextCursor) break
      cursor = page.nextCursor
    }
    return entries
  }

  async getCheckpoint(editionId: string, signal?: AbortSignal): Promise<V2Checkpoint | null> {
    const result = await this.request<V2Checkpoint | undefined>(`editions/${encodeURIComponent(editionId)}/progress`, {
      signal,
      allowEmpty: true,
    })
    return result ?? null
  }

  saveCheckpoint(
    readerId: string,
    editionId: string,
    input: { href: string; offset: number; baseRevision?: number; operationId?: string },
  ): Promise<V2Checkpoint> {
    const headers: Record<string, string> = {
      'Idempotency-Key': input.operationId ?? crypto.randomUUID(),
      'WordPerch-Reader': readerId,
      ...(input.baseRevision ? { 'If-Match': `"${input.baseRevision}"` } : { 'If-None-Match': '*' }),
    }
    return this.request(`editions/${encodeURIComponent(editionId)}/progress`, {
      method: 'PUT',
      headers,
      body: { href: input.href, offset: input.offset },
    })
  }

  listDisplays(): Promise<V2DisplayDevice[]> {
    return this.request('devices')
  }

  inspectDisplayCode(code: string): Promise<V2DisplayDevice> {
    return this.request('pairings/review', { method: 'POST', body: { code: code.trim().toUpperCase() } })
  }

  approveDisplay(displayId: string, code: string): Promise<void> {
    return this.request(`pairings/${encodeURIComponent(displayId)}/approve`, {
      method: 'POST',
      body: { code: code.trim().toUpperCase() },
      allowEmpty: true,
    })
  }

  revokeDisplay(displayId: string): Promise<void> {
    return this.request(`devices/${encodeURIComponent(displayId)}`, { method: 'DELETE', allowEmpty: true })
  }

  runAssistantTurn(turn: V2AssistantTurnRequest): Promise<V2AssistantTurnResponse> {
    return this.request('assistant/turns', {
      method: 'POST',
      body: { ...turn, operationId: turn.operationId ?? crypto.randomUUID() },
    })
  }

  searchNotes(query: string): Promise<V2NoteSearchHit[]> {
    const params = new URLSearchParams({ q: query.trim() })
    return this.request(`notes/search?${params.toString()}`)
  }

  presentOnDisplay(
    displayId: string,
    input: {
      editionId?: string
      componentKind?: 'passage' | 'note' | 'draft' | 'recap'
      title: string
      quote?: string
      href?: string
      start?: number
      end?: number
      draftText?: string
    },
  ): Promise<V2DisplayPresentation> {
    return this.request(`displays/${encodeURIComponent(displayId)}/presentation`, {
      method: 'POST',
      body: { displayId, componentKind: 'passage', ...input },
    })
  }

  dismissDisplayPresentation(displayId: string): Promise<void> {
    return this.request(`displays/${encodeURIComponent(displayId)}/presentation`, {
      method: 'DELETE',
      allowEmpty: true,
    })
  }
}
