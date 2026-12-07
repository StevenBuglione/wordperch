import type { components } from './setup.generated'

type Writer = components['schemas']['ReadingWriter']
type Batch = components['schemas']['ReadingBatch']
type Ack = components['schemas']['ReadingAck']

const headers = {'Content-Type': 'application/json'}

export function trackReading(api: URL, edition: string, href: string, offset: number, baseRevision: number) {
  const url = new URL(`editions/${encodeURIComponent(edition)}/read-ranges`, api)
  const writer = fetch(`${url}/writer`, {
    method: 'POST', headers, body: JSON.stringify({href, offset, baseRevision}), signal: AbortSignal.timeout(4000),
  }).then(async response => response.ok ? await response.json() as Writer : undefined).catch(() => undefined)

  let sequence = 0
  let desiredEnd = offset
  let acceptedEnd = offset
  let lastFlush = performance.now()
  let sending = Promise.resolve()
  let failed = false
  let closed = false

  async function flush() {
    const lease = await writer
    if (!lease || failed || desiredEnd <= acceptedEnd) return
    const batch: Batch = {epoch: lease.epoch, sequence: sequence + 1, end: desiredEnd, operationId: crypto.randomUUID()}
    for (let attempt = 0; attempt < 2; attempt++) {
      try {
        const response = await fetch(url, {
          method: 'POST', headers, body: JSON.stringify(batch), signal: AbortSignal.timeout(4000),
        })
        if (response.ok) {
          const value: Ack = await response.json()
          sequence = value.sequence
          acceptedEnd = value.end
          return
        }
        break
      } catch {
        // Retry the same receipt after an interrupted response.
      }
    }
    failed = true
  }

  function enqueue() {
    lastFlush = performance.now()
    sending = sending.then(flush)
  }

  return {
    observed(end: number) {
      if (closed || failed) return
      desiredEnd = Math.max(desiredEnd, end)
      if (performance.now() - lastFlush >= 3000) enqueue()
    },
    async close() {
      if (closed) return
      closed = true
      enqueue()
      await sending
      const lease = await writer
      if (lease) await fetch(`${url}/writer/${lease.epoch}`, {
        method: 'DELETE', signal: AbortSignal.timeout(3000), keepalive: true,
      }).catch(() => undefined)
    },
  }
}

export type ReadingTracker = ReturnType<typeof trackReading>
