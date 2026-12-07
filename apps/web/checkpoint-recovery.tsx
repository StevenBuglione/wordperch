import { useState, type FormEvent } from 'react'
import { Button } from '@astryxdesign/core/Button'
import { VStack } from '@astryxdesign/core/Layout'
import { Text } from '@astryxdesign/core/Text'
import { TextInput } from '@astryxdesign/core/TextInput'
import type { components } from './setup.generated'

type Checkpoint = components['schemas']['Checkpoint']
type Preview = components['schemas']['CheckpointRecoveryPreview']
type RecoveryCode = components['schemas']['CheckpointRecoveryCode']

export function CheckpointRecovery({ api, edition, checkpoint, onRestored }: {
  api: URL
  edition: string
  checkpoint?: Checkpoint
  onRestored: (position: Checkpoint) => void
}) {
  const [open, setOpen] = useState(false)
  const [issued, setIssued] = useState<RecoveryCode>()
  const [code, setCode] = useState('')
  const [preview, setPreview] = useState<Preview>()
  const [busy, setBusy] = useState(false)
  const [message, setMessage] = useState('')

  async function request(action: 'export' | 'preview' | 'restore') {
    if (busy) return
    setBusy(true)
    setMessage('')
    try {
      const response = await fetch(new URL(`editions/${encodeURIComponent(edition)}/checkpoint-recovery/${action}`, api), {
        method: 'POST', headers: {'Content-Type': 'application/json'},
        body: action === 'export' ? undefined : JSON.stringify({code: code.trim()}),
        signal: AbortSignal.timeout(6000),
      })
      if (!response.ok) {
        if (response.status === 409) setMessage('This edition already has a saved position.')
        else if (response.status === 404) setMessage('The code is unavailable for this edition. Open the original edition and check the code.')
        else throw new Error()
        setPreview(undefined)
        return
      }
      if (action === 'export') setIssued(await response.json() as RecoveryCode)
      else if (action === 'preview') setPreview(await response.json() as Preview)
      else {
        onRestored(await response.json() as Checkpoint)
        setCode('')
        setPreview(undefined)
        setMessage('Reading position restored.')
      }
    } catch {
      setMessage('Could not reach WordPerch. Try again.')
    } finally {
      setBusy(false)
    }
  }

  function submit(event: FormEvent) {
    event.preventDefault()
    void request(preview ? 'restore' : 'preview')
  }

  return <VStack gap={2}>
    <Button variant="ghost" label={open ? 'Close bookmark recovery' : 'Bookmark recovery'} onClick={() => {
      setOpen(!open)
      if (open) {
        setCode('')
        setIssued(undefined)
        setPreview(undefined)
        setMessage('')
      }
    }} isDisabled={busy} />
    {open && <>
      {checkpoint ? <>
        <Text>Save a recovery code before replacing Kavita to bring this position into an identical EPUB.</Text>
        <Button label="Create recovery code" variant="secondary" onClick={() => void request('export')} isDisabled={busy} />
        {issued && <>
          <Text>Keep this code private. It expires {new Date(issued.expiresAt * 1000).toLocaleDateString()}.</Text>
          <TextInput label="Bookmark recovery code" value={issued.code} isReadOnly />
        </>}
      </> : <form onSubmit={submit}><VStack gap={2}>
        <Text>Restore a saved position from a previous Kavita source.</Text>
        {preview ? <Text>Restore the bookmark from library generation {preview.sourceGeneration} at {preview.href}, offset {preview.offset}?</Text>
          : <TextInput label="Bookmark recovery code" type="password" value={code} onChange={setCode} autoComplete="off" />}
        <Button type="submit" label={preview ? 'Restore reading position' : 'Review bookmark'} isDisabled={busy || code.trim().length !== 43} />
        {preview && <Button type="button" variant="ghost" label="Enter another code" onClick={() => setPreview(undefined)} />}
      </VStack></form>}
      {message && <Text role="status">{message}</Text>}
    </>}
  </VStack>
}
