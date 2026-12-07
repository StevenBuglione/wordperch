import type { PendingCheckpoint } from './offline'
import type { components } from './setup.generated'

type Saved = components['schemas']['Checkpoint']

export type CheckpointResult =
  | { kind: 'saved'; current: Saved }
  | { kind: 'conflict'; current?: Saved }
  | { kind: 'retry' }

export async function publishCheckpoint(api: URL, readerId: string, edition: string, request: PendingCheckpoint,
                                        signal?: AbortSignal): Promise<CheckpointResult> {
  const headers: Record<string, string> = {
    'Content-Type': 'application/json', 'Idempotency-Key': request.id, 'WordPerch-Reader': readerId,
  }
  if (request.base === undefined) headers['If-None-Match'] = '*'
  else headers['If-Match'] = `"${request.base}"`
  const response = await fetch(new URL(`editions/${encodeURIComponent(edition)}/progress`, api), {
    method: 'PUT', headers, signal, body: JSON.stringify({href: request.href, offset: request.offset}),
  })
  if (response.ok) return {kind: 'saved', current: await response.json()}
  if (response.status === 412) {
    const conflict: components['schemas']['StaleCheckpoint'] = await response.json()
    return {kind: 'conflict', current: conflict.current ?? undefined}
  }
  return {kind: 'retry'}
}
