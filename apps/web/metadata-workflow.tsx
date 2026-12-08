import { useEffect, useState } from 'react'
import { Button } from '@astryxdesign/core/Button'
import { CheckboxInput } from '@astryxdesign/core/CheckboxInput'
import { HStack, VStack } from '@astryxdesign/core/Layout'
import { RadioList, RadioListItem } from '@astryxdesign/core/RadioList'
import { Heading, Text } from '@astryxdesign/core/Text'
import { TextArea } from '@astryxdesign/core/TextArea'
import { TextInput } from '@astryxdesign/core/TextInput'
import type { components } from './setup.generated'

type Provider = components['schemas']['ProviderDescriptor']
type BatchStatus = components['schemas']['MetadataBatchStatus']
type Schedule = components['schemas']['MetadataScheduleView']
type EnrichmentField = components['schemas']['EnrichmentField']
type EnrichmentProjection = components['schemas']['EnrichmentProjection']

export function ShelfMetadataPanel({
  api,
  selecting,
  selected,
  onToggleSelect,
  onClearSelection,
}: {
  api: URL
  selecting: boolean
  selected: Map<string, string>
  onToggleSelect: () => void
  onClearSelection: () => void
}) {
  const [providers, setProviders] = useState<Provider[]>([])
  const [providerId, setProviderId] = useState('')
  const [remoteConsent, setRemoteConsent] = useState(false)
  const [mode, setMode] = useState<'now' | 'daily' | 'weekly'>('now')
  const [localTime, setLocalTime] = useState('03:00')
  const [dayOfWeek, setDayOfWeek] = useState('1')
  const [batch, setBatch] = useState<BatchStatus>()
  const [schedules, setSchedules] = useState<Schedule[]>([])
  const [busy, setBusy] = useState(false)
  const [status, setStatus] = useState('')
  const [error, setError] = useState('')
  const zoneId = Intl.DateTimeFormat().resolvedOptions().timeZone || 'UTC'

  useEffect(() => {
    const abort = new AbortController()
    void fetch(new URL('providers', api), {signal: abort.signal}).then(async response => {
      if (!response.ok) return
      const list = await response.json() as Provider[]
      if (abort.signal.aborted) return
      setProviders(list)
      const firstReady = list.find(item => item.granted && item.ready) ?? list.find(item => item.granted)
      if (firstReady) setProviderId(firstReady.id)
    }).catch(() => {})
    void fetch(new URL('metadata/schedules', api), {signal: abort.signal}).then(async response => {
      if (response.ok && !abort.signal.aborted) setSchedules(await response.json() as Schedule[])
    }).catch(() => {})
    return () => abort.abort()
  }, [api])

  const grantedProviders = providers.filter(item => item.granted)
  const activeProvider = grantedProviders.find(item => item.id === providerId) ?? grantedProviders[0]

  async function submitSelection() {
    if (!selected.size || !activeProvider) return
    setBusy(true)
    setError('')
    setStatus('')
    const items = [...selected.keys()].map(seriesId => ({seriesId}))
    try {
      if (mode === 'now') {
        const body: components['schemas']['CreateMetadataBatchRequest'] = {
          operationId: crypto.randomUUID(),
          items,
          recipe: 'chapter_summary',
          language: 'en',
          visibility: 'private',
          providerId: activeProvider.id,
          consent: true,
          remoteConsent: activeProvider.destination === 'remote' ? remoteConsent : false,
        }
        const response = await fetch(new URL('metadata/batches', api), {
          method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify(body),
          signal: AbortSignal.timeout(7000),
        })
        if (!response.ok) {
          setError(response.status === 403 ? 'Provider permission or remote consent is required.' : 'Could not queue metadata batch.')
          return
        }
        setBatch(await response.json() as BatchStatus)
        setStatus(`Queued metadata generation for ${items.length} book${items.length === 1 ? '' : 's'}.`)
        onClearSelection()
      } else {
        const body: components['schemas']['CreateMetadataScheduleRequest'] = {
          items,
          rule: mode,
          localTime,
          dayOfWeek: mode === 'weekly' ? Number(dayOfWeek) : undefined,
          zoneId,
          recipe: 'chapter_summary',
          language: 'en',
          visibility: 'private',
          providerId: activeProvider.id,
          consent: true,
          remoteConsent: activeProvider.destination === 'remote' ? remoteConsent : false,
        }
        const response = await fetch(new URL('metadata/schedules', api), {
          method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify(body),
          signal: AbortSignal.timeout(7000),
        })
        if (!response.ok) {
          setError(response.status === 403 ? 'Scheduling permission is required.' : 'Could not save metadata schedule.')
          return
        }
        const created = await response.json() as Schedule
        setSchedules(previous => [created, ...previous])
        setStatus(`Scheduled ${mode} metadata generation (${zoneId}).`)
        onClearSelection()
      }
    } catch {
      setError('Could not reach the server.')
    } finally {
      setBusy(false)
    }
  }

  async function refreshBatch(id: string) {
    const response = await fetch(new URL(`metadata/batches/${encodeURIComponent(id)}`, api)).catch(() => undefined)
    if (response?.ok) setBatch(await response.json() as BatchStatus)
  }

  async function jobAction(jobId: string, action: 'cancel' | 'retry') {
    const response = await fetch(new URL(`metadata/jobs/${encodeURIComponent(jobId)}/${action}`, api), {method: 'POST'}).catch(() => undefined)
    if (response?.ok && batch) await refreshBatch(batch.id)
  }

  async function toggleSchedule(schedule: Schedule) {
    const body: components['schemas']['UpdateMetadataScheduleRequest'] = {etag: schedule.etag, paused: !schedule.paused}
    const response = await fetch(new URL(`metadata/schedules/${encodeURIComponent(schedule.id)}`, api), {
      method: 'PATCH', headers: {'Content-Type': 'application/json'}, body: JSON.stringify(body),
    }).catch(() => undefined)
    if (response?.ok) {
      const updated = await response.json() as Schedule
      setSchedules(previous => previous.map(item => item.id === updated.id ? updated : item))
    }
  }

  async function removeSchedule(id: string) {
    const response = await fetch(new URL(`metadata/schedules/${encodeURIComponent(id)}`, api), {method: 'DELETE'}).catch(() => undefined)
    if (response?.ok) {
      setSchedules(previous => previous.filter(item => item.id !== id))
      setStatus('Schedule deleted. Previously accepted jobs remain unaffected.')
    }
  }

  return <VStack gap={2}>
    <HStack gap={2} wrap="wrap">
      <Button label={selecting ? 'Done selecting books' : 'Select books'} variant="secondary" onClick={onToggleSelect} />
      {selected.size > 0 && <Button label={`Clear selection (${selected.size})`} variant="ghost" onClick={onClearSelection} />}
    </HStack>
    {selecting && <VStack gap={2}>
      <Text>{selected.size} book{selected.size === 1 ? '' : 's'} selected across pages.</Text>
      {grantedProviders.length === 0 ? (
        <Text role="status">No granted AI provider is available for metadata generation. Reading still works without AI.</Text>
      ) : <>
        <RadioList label="Provider" value={activeProvider?.id ?? ''} onChange={setProviderId}>
          {grantedProviders.map(item => <RadioListItem key={item.id} value={item.id}
            label={`${item.model} (${item.destination === 'local' ? 'Local' : 'Remote'})`} />)}
        </RadioList>
        {activeProvider?.destination === 'remote' && <CheckboxInput
          label="Consent to send selected book excerpts to this remote provider"
          value={remoteConsent}
          onChange={setRemoteConsent} />}
        <RadioList label="When to run" value={mode} onChange={value => setMode(value as 'now' | 'daily' | 'weekly')}>
          <RadioListItem value="now" label="Run now" />
          {activeProvider?.canSchedule && <RadioListItem value="daily" label="Daily" />}
          {activeProvider?.canSchedule && <RadioListItem value="weekly" label="Weekly" />}
        </RadioList>
        {mode !== 'now' && <HStack gap={2} wrap="wrap">
          <TextInput label={`Local time (${zoneId}, HH:MM)`} value={localTime} onChange={setLocalTime} />
          {mode === 'weekly' && <TextInput label="Day of week (1=Mon..7=Sun)" value={dayOfWeek} onChange={setDayOfWeek} />}
        </HStack>}
        <Button label={mode === 'now' ? 'Generate metadata' : 'Save metadata schedule'}
          isDisabled={busy || selected.size === 0 || (activeProvider?.destination === 'remote' && !remoteConsent)}
          onClick={() => void submitSelection()} />
      </>}
    </VStack>}
    {error && <Text role="alert">{error}</Text>}
    {status && <Text role="status">{status}</Text>}
    {batch && <VStack gap={1}>
      <Heading level={3}>Metadata batch</Heading>
      <Text>Completed: {batch.completed} · Pending: {batch.pending} · Blocked: {batch.blocked} · Failed: {batch.failed} · Cancelled: {batch.cancelled}</Text>
      <Button label="Refresh batch" variant="ghost" onClick={() => void refreshBatch(batch.id)} />
      {batch.jobs.map(job => <HStack key={job.id} gap={2} wrap="wrap">
        <Text>{job.editionId ? 'Verified edition' : 'Edition to verify'} · {job.state}{job.reason ? ` (${job.reason})` : ''}</Text>
        {(job.state === 'queued' || job.state === 'running') && <Button label="Cancel" variant="ghost" onClick={() => void jobAction(job.id, 'cancel')} />}
        {(job.state === 'failed' || job.state === 'blocked' || job.state === 'cancelled') && <Button label="Retry" variant="secondary" onClick={() => void jobAction(job.id, 'retry')} />}
      </HStack>)}
    </VStack>}
    {schedules.length > 0 && <VStack gap={1}>
      <Heading level={3}>Metadata schedules</Heading>
      {schedules.map(item => <HStack key={item.id} gap={2} wrap="wrap">
        <Text>{item.rule} at {item.localTime} ({item.zoneId}) · {item.items.length} book{item.items.length === 1 ? '' : 's'}{item.paused ? ' · Paused' : ''}{item.nextRunLocal ? ` · Next: ${item.nextRunLocal}` : ''}</Text>
        <Button label={item.paused ? 'Resume' : 'Pause'} variant="ghost" onClick={() => void toggleSchedule(item)} />
        <Button label="Delete" variant="ghost" onClick={() => void removeSchedule(item.id)} />
      </HStack>)}
    </VStack>}
  </VStack>
}

export function EditionEnrichmentsPanel({ api, edition }: { api: URL; edition: string }) {
  const [open, setOpen] = useState(false)
  const [fields, setFields] = useState<EnrichmentField[]>([])
  const [editing, setEditing] = useState<string>()
  const [draft, setDraft] = useState('')
  const [message, setMessage] = useState('')
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)

  async function load() {
    setError('')
    try {
      const response = await fetch(new URL(`editions/${encodeURIComponent(edition)}/enrichments`, api), {signal: AbortSignal.timeout(5000)})
      if (!response.ok) throw new Error()
      const data = await response.json() as EnrichmentProjection
      setFields(data.fields)
    } catch {
      setError('Could not load edition enrichments.')
    }
  }

  async function saveEdit(field: EnrichmentField) {
    setBusy(true)
    setError('')
    setMessage('')
    try {
      const body: components['schemas']['EnrichmentEditRequest'] = {
        audience: field.audience,
        expectedRevision: field.revision,
        operationId: crypto.randomUUID(),
        valueText: draft,
        protected: true,
      }
      const response = await fetch(new URL(`editions/${encodeURIComponent(edition)}/enrichments/${field.fieldKey}`, api), {
        method: 'PATCH', headers: {'Content-Type': 'application/json'}, body: JSON.stringify(body),
      })
      if (response.status === 409) {
        setError('This field changed elsewhere. Reload enrichments before saving.')
        return
      }
      if (!response.ok) throw new Error()
      const updated = await response.json() as EnrichmentField
      setFields(previous => previous.map(item => item.fieldKey === updated.fieldKey && item.audience === updated.audience ? updated : item))
      setEditing(undefined)
      setMessage('Saved and protected your correction.')
    } catch {
      setError('Could not save the correction.')
    } finally {
      setBusy(false)
    }
  }

  async function exportZip() {
    setError('')
    try {
      const body: components['schemas']['MetadataExportRequest'] = {editionId: edition, mode: 'filtered', audience: 'private'}
      const response = await fetch(new URL('metadata/exports', api), {
        method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify(body),
      })
      if (!response.ok) throw new Error()
      const blob = await response.blob()
      const link = document.createElement('a')
      link.href = URL.createObjectURL(blob)
      link.download = 'wordperch-metadata.wordperch.zip'
      link.click()
      URL.revokeObjectURL(link.href)
      setMessage('Exported portable metadata bundle (.wordperch.zip).')
    } catch {
      setError('Could not export metadata bundle.')
    }
  }

  return <VStack gap={2}>
    <Button label={open ? 'Close enrichments' : 'Enrichments'} variant="ghost" onClick={() => {
      const next = !open
      setOpen(next)
      if (next) void load()
    }} />
    {open && <VStack gap={2}>
      <HStack gap={2} wrap="wrap">
        <Button label="Refresh enrichments" variant="ghost" onClick={() => void load()} />
        <Button label="Export .wordperch.zip" variant="secondary" onClick={() => void exportZip()} />
      </HStack>
      {error && <Text role="alert">{error}</Text>}
      {message && <Text role="status">{message}</Text>}
      {fields.length === 0 ? <Text>No spoiler-safe enrichments are available at your current confirmed reading position.</Text> :
        fields.map(field => <VStack key={`${field.audience}/${field.fieldKey}`} gap={1}>
          <Heading level={3}>{field.fieldKey} · Rev {field.revision}{field.protected ? ' · Protected' : ''}</Heading>
          <Text>{field.valueText}</Text>
          {field.quote && <Text>“{field.quote}”</Text>}
          {editing === `${field.audience}/${field.fieldKey}` ? <VStack gap={2}>
            <TextArea label="Correction" value={draft} onChange={setDraft} rows={3} maxLength={2000} />
            <HStack gap={2}>
              <Button label="Save & protect" isDisabled={busy || !draft.trim()} onClick={() => void saveEdit(field)} />
              <Button label="Cancel" variant="ghost" onClick={() => setEditing(undefined)} />
            </HStack>
          </VStack> : <Button label="Edit & protect" variant="secondary" onClick={() => {
            setEditing(`${field.audience}/${field.fieldKey}`)
            setDraft(field.valueText)
          }} />}
        </VStack>)}
    </VStack>}
  </VStack>
}
