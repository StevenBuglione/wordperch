import { describe, expect, it, vi } from 'vitest'
import { detectV2Server, normalizeV2Origin, V2ClientError, WordPerchV2Client } from './v2-client'

describe('WordPerch 2.0 client adapter', () => {
  it('enforces strict HTTPS except loopback development', () => {
    expect(normalizeV2Origin('https://venus.tail80c491.ts.net:8443/')).toBe('https://venus.tail80c491.ts.net:8443')
    expect(normalizeV2Origin('http://127.0.0.1:8785')).toBe('http://127.0.0.1:8785')
    expect(() => normalizeV2Origin('http://192.168.1.50:8785')).toThrow(/HTTPS/i)
    expect(() => normalizeV2Origin('https://user:pass@venus.tail80c491.ts.net')).toThrow(/credentials/i)
    expect(() => normalizeV2Origin('https://venus.tail80c491.ts.net/?pair=ABC')).toThrow(/query/i)
  })

  it('detects v2 server capabilities cleanly and ignores non-v2 endpoints', async () => {
    const okFetch = vi.fn().mockResolvedValue(new Response(JSON.stringify({ status: 'ok', claimed: true }), { status: 200 }))
    expect(await detectV2Server('https://venus.tail80c491.ts.net:8443', okFetch)).toEqual({ status: 'ok', claimed: true })

    const failFetch = vi.fn().mockResolvedValue(new Response('not found', { status: 404 }))
    expect(await detectV2Server('https://nixos.tail80c491.ts.net', failFetch)).toBeNull()
  })

  it('sends optimistic-concurrency checkpoint headers and surfaces 409 conflicts', async () => {
    const calls: Array<{ url: string; init?: RequestInit }> = []
    const mockFetch = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
      calls.push({ url: String(input), init })
      if (calls.length === 1) {
        return new Response(JSON.stringify({ editionId: 'ed-1', href: 'ch1.xhtml', offset: 42, revision: 1 }), { status: 200 })
      }
      return new Response(
        JSON.stringify({
          code: 'checkpoint_conflict',
          current: { editionId: 'ed-1', href: 'ch1.xhtml', offset: 90, revision: 2 },
        }),
        { status: 409 },
      )
    })

    const client = new WordPerchV2Client('https://venus.tail80c491.ts.net:8443', mockFetch as typeof fetch)
    const saved = await client.saveCheckpoint('reader-1', 'ed-1', { href: 'ch1.xhtml', offset: 42, operationId: 'op-1' })
    expect(saved.revision).toBe(1)
    const h1 = new Headers(calls[0].init?.headers)
    expect(h1.get('If-None-Match')).toBe('*')
    expect(h1.get('Idempotency-Key')).toBe('op-1')
    expect(h1.get('WordPerch-Reader')).toBe('reader-1')

    await expect(
      client.saveCheckpoint('reader-1', 'ed-1', { href: 'ch1.xhtml', offset: 60, baseRevision: 1, operationId: 'op-2' }),
    ).rejects.toSatisfy((err: unknown) => {
      return err instanceof V2ClientError && err.status === 409 && err.code === 'checkpoint_conflict' && err.conflict?.revision === 2
    })
    const h2 = new Headers(calls[1].init?.headers)
    expect(h2.get('If-Match')).toBe('"1"')
  })

  it('supports QR display pairing approval, WP-08 assistant turns, and spoiler-safe note search', async () => {
    const mockFetch = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
      const url = String(input)
      if (url.endsWith('/api/v2/pairings/review')) {
        return new Response(JSON.stringify({ id: 'tv-1', name: 'Sony BRAVIA' }), { status: 200 })
      }
      if (url.endsWith('/api/v2/pairings/tv-1/approve')) {
        return new Response(null, { status: 204 })
      }
      if (url.endsWith('/api/v2/assistant/turns')) {
        const body = JSON.parse(String(init?.body))
        return new Response(
          JSON.stringify({
            turnId: 't-1',
            assistantName: 'Jeff',
            intent: 'set_pace',
            reply: `Set reading pace to 320 WPM.`,
            citations: [],
            receipt: { action: 'set_pace', appliedWpm: 320 },
            pendingOptions: [],
            echoedQuery: body.query,
          }),
          { status: 200 },
        )
      }
      if (url.includes('/api/v2/notes/search?q=lantern')) {
        return new Response(
          JSON.stringify([{ noteId: 'n-1', editionId: 'ed-1', href: 'ch1.xhtml', question: 'Why the lantern?', quote: 'brass lantern', reflection: 'Watchfulness', revision: 2 }]),
          { status: 200 },
        )
      }
      return new Response('unexpected', { status: 500 })
    })

    const client = new WordPerchV2Client('https://venus.tail80c491.ts.net:8443', mockFetch as typeof fetch)
    const display = await client.inspectDisplayCode('q5p7sqt3')
    expect(display.name).toBe('Sony BRAVIA')
    await client.approveDisplay(display.id, 'q5p7sqt3')

    const turn = await client.runAssistantTurn({ query: 'set pace to 320' })
    expect(turn.receipt?.appliedWpm).toBe(320)

    const hits = await client.searchNotes('lantern')
    expect(hits).toHaveLength(1)
    expect(hits[0].noteId).toBe('n-1')
  })

  it('paginates scoped shelf into CatalogEntry list and fetches ranged EPUB content', async () => {
    const mockFetch = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
      const url = String(input)
      if (url.endsWith('/api/v2/books')) {
        return new Response(JSON.stringify({
          books: [{ id: 'b-1', title: 'Book One', library: 'Fiction' }],
          libraries: ['Fiction'],
          nextCursor: 'cur-2',
        }), { status: 200 })
      }
      if (url.endsWith('/api/v2/books?cursor=cur-2')) {
        return new Response(JSON.stringify({
          books: [{ id: 'b-2', title: 'Book Two', library: 'Fiction' }],
          libraries: ['Fiction'],
          nextCursor: null,
        }), { status: 200 })
      }
      if (url.endsWith('/api/v2/editions/ed-1/content')) {
        const range = new Headers(init?.headers).get('Range')
        expect(range).toBe('bytes=0-15')
        return new Response(new Uint8Array([0x50, 0x4b, 0x03, 0x04]), { status: 206 })
      }
      return new Response('unexpected', { status: 500 })
    })

    const client = new WordPerchV2Client('https://venus.tail80c491.ts.net:8443', mockFetch as typeof fetch)
    const catalog = await client.listAllCatalogEntries()
    expect(catalog.map(c => c.id)).toEqual(['b-1', 'b-2'])

    const epubRes = await client.downloadEpubRange('ed-1', 'bytes=0-15')
    expect(epubRes.status).toBe(206)
    expect(new Uint8Array(await epubRes.arrayBuffer())).toEqual(new Uint8Array([0x50, 0x4b, 0x03, 0x04]))
  })
})
