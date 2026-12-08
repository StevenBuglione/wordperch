import { useEffect, useState } from 'react'
import { Button } from '@astryxdesign/core/Button'
import { HStack, Section, VStack } from '@astryxdesign/core/Layout'
import { Heading, Text } from '@astryxdesign/core/Text'
import type { components } from './setup.generated'

type Grant = components['schemas']['LocalProviderGrant']

export function ProviderGrants({api}: {api: URL}) {
  const [readers, setReaders] = useState<Grant[]>([])
  const [refreshCount, setRefreshCount] = useState(0)
  const [busy, setBusy] = useState('')
  const [message, setMessage] = useState('')
  const endpoint = new URL('admin/local-provider/grants', api).href
  useEffect(() => {
    const abort = new AbortController()
    void fetch(endpoint, {signal: abort.signal}).then(async response => {
      if (!response.ok) throw new Error()
      setReaders(await response.json())
    }).catch(() => { if (!abort.signal.aborted) setMessage('Could not load local model access.') })
    return () => abort.abort()
  }, [endpoint, refreshCount])

  async function setGrant(reader: Grant, data: components['schemas']['LocalProviderGrantUpdate']) {
    setBusy(reader.id)
    setMessage('')
    try {
      const response = await fetch(`${endpoint}/${reader.id}`, {
        method: 'PUT', headers: {'Content-Type': 'application/json'}, body: JSON.stringify(data), signal: AbortSignal.timeout(5000),
      })
      if (!response.ok) throw new Error()
      const updated: Grant = await response.json()
      setReaders(previous => previous.map(item => item.id === updated.id ? updated : item))
    } catch { setMessage('Could not change model access. Try again.') }
    finally { setBusy('') }
  }

  return <Section><VStack gap={2}>
    <Heading level={2}>Local model access</Heading>
    {readers.length === 0 && !message && <Text>Available after the local model is configured and a reader signs in.</Text>}
    {readers.map(reader => <HStack key={reader.id} gap={2} vAlign="center" wrap="wrap">
      <Text>{reader.name}</Text>
      <Button label={reader.allowed ? `Revoke access for ${reader.name}` : `Allow access for ${reader.name}`}
        variant="secondary" isDisabled={Boolean(busy)} onClick={() => void setGrant(reader, {allowed: !reader.allowed})} />
      {reader.allowed && <Button label={reader.canSchedule ? `Revoke scheduling for ${reader.name}` : `Allow scheduling for ${reader.name}`}
        variant="ghost" isDisabled={Boolean(busy)} onClick={() => void setGrant(reader, {allowed: true, canSchedule: !reader.canSchedule})} />}
    </HStack>)}
    {message && <Text role="status">{message}</Text>}
    <Button label="Refresh model access" variant="ghost" onClick={() => { setMessage(''); setRefreshCount(value => value + 1) }} />
  </VStack></Section>
}
