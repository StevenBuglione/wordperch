import { useEffect, useState, type FormEvent } from 'react'
import { Button } from '@astryxdesign/core/Button'
import { Divider } from '@astryxdesign/core/Divider'
import { Card, HStack, VStack } from '@astryxdesign/core/Layout'
import { List, ListItem } from '@astryxdesign/core/List'
import { RadioList, RadioListItem } from '@astryxdesign/core/RadioList'
import { Heading, Text } from '@astryxdesign/core/Text'
import { TextArea } from '@astryxdesign/core/TextArea'
import { TextInput } from '@astryxdesign/core/TextInput'
import type { components } from './setup.generated'
import type { OpenSection } from './reading-blocks'

type Device = components['schemas']['DisplayDevice']

interface AssistantCandidateOption {
  optionId: string
  ordinal: number
  label: string
  seriesId?: string | null
  editionId?: string | null
  href?: string | null
  requestedWpm?: number | null
}

interface AssistantCitation {
  editionId: string
  href: string
  start: number
  end: number
  quote: string
}

interface AssistantActionReceipt {
  action: string
  appliedWpm?: number | null
  chosenSeriesId?: string | null
  chosenEditionId?: string | null
  chosenHref?: string | null
  presentationRevision?: number | null
  cancelled?: boolean
}

interface AssistantTurnResponse {
  turnId: string
  assistantName: string
  intent: string
  reply: string
  citations: AssistantCitation[]
  receipt?: AssistantActionReceipt | null
  pendingOptions: AssistantCandidateOption[]
  pendingExpiresAt?: number | null
  usedTemporaryChapter?: string | null
}

interface DisplayPresentationView {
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
  noteId?: string | null
  noteRevision?: number | null
  ackRevision: number
  updatedAt: number
}

interface NoteSearchHit {
  noteId: string
  editionId: string
  href: string
  question: string
  quote: string
  reflection: string
  revision: number
}

export function NotebookSearchPanel({ api }: { api: URL }) {
  const [open, setOpen] = useState(false)
  const [query, setQuery] = useState('')
  const [hits, setHits] = useState<NoteSearchHit[]>()
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')

  async function runSearch(event: FormEvent) {
    event.preventDefault()
    const trimmed = query.trim()
    if (!trimmed || busy) return
    setBusy(true)
    setError('')
    try {
      const url = new URL('notes/search', api)
      url.searchParams.set('q', trimmed)
      const response = await fetch(url, {signal: AbortSignal.timeout(7000)})
      if (!response.ok) {
        setError('Could not search your saved notes.')
        return
      }
      setHits(await response.json() as NoteSearchHit[])
    } catch {
      setError('Could not reach the server.')
    } finally {
      setBusy(false)
    }
  }

  if (!open) {
    return <HStack gap={2}>
      <Button label="Search notes" variant="secondary" onClick={() => setOpen(true)} />
    </HStack>
  }

  return <Card variant="elevated" padding={5}>
    <VStack gap={3}>
      <HStack gap={2} hAlign="between" vAlign="center" wrap="wrap">
        <VStack gap={1}>
          <Text type="label" color="accent">Spoiler-safe FTS5 search</Text>
          <Heading level={3} type="title-2">Notebook search</Heading>
        </VStack>
        <Button label="Hide" variant="ghost" onClick={() => setOpen(false)} />
      </HStack>
      <Text type="supporting" color="secondary">
        Searches only your own saved study notes within chapters you have already read.
      </Text>
      <form onSubmit={event => void runSearch(event)}>
        <HStack gap={2} vAlign="end" wrap="wrap">
          <TextInput label="Find in notes" type="search" value={query} onChange={setQuery} />
          <Button label="Search notes" type="submit" variant="primary" isDisabled={busy || !query.trim()} />
        </HStack>
      </form>
      {error && <Text role="alert">{error}</Text>}
      {hits && (hits.length === 0
        ? <Text role="status" color="secondary">No saved notes matched within your confirmed reading scope.</Text>
        : <List aria-label="Note search results">{hits.map(hit => (
          <ListItem
            key={hit.noteId}
            label={hit.question || 'Saved study note'}
            description={`${hit.href} · rev ${hit.revision}${hit.reflection ? ` — ${hit.reflection}` : hit.quote ? ` — “${hit.quote}”` : ''}`}
          />
        ))}</List>)}
    </VStack>
  </Card>
}

export function ReadingAssistantPanel({
  api,
  editionId,
  href,
  offset,
  sections,
  onPaceChange,
}: {
  api: URL
  editionId: string
  href: string
  offset: number
  sections: OpenSection[]
  onPaceChange?: (wpm: number) => void
}) {
  const [open, setOpen] = useState(false)
  const [query, setQuery] = useState('')
  const [tempChapter, setTempChapter] = useState('')
  const [screenRevision, setScreenRevision] = useState(1)
  const [turn, setTurn] = useState<AssistantTurnResponse>()
  const [busy, setBusy] = useState(false)
  const [status, setStatus] = useState('')
  const [error, setError] = useState('')
  const [devices, setDevices] = useState<Device[]>([])
  const [selectedDisplay, setSelectedDisplay] = useState('')
  const [draftText, setDraftText] = useState('')
  const [presentation, setPresentation] = useState<DisplayPresentationView>()
  const [savedNoteRevision, setSavedNoteRevision] = useState<number>()

  useEffect(() => {
    if (!open) return
    const abort = new AbortController()
    void fetch(new URL('devices', api), {signal: abort.signal}).then(async response => {
      if (!response.ok || abort.signal.aborted) return
      const list = await response.json() as Device[]
      if (abort.signal.aborted) return
      setDevices(list)
      if (list.length > 0) setSelectedDisplay(prev => prev || list[0].id)
    }).catch(() => {})
    return () => abort.abort()
  }, [api, open])

  async function submitTurn(text: string, pendingTurnId?: string) {
    const trimmed = text.trim()
    if (!trimmed || busy) return
    setBusy(true)
    setError('')
    setStatus('')
    try {
      const response = await fetch(new URL('assistant/turns', api), {
        method: 'POST',
        headers: {'Content-Type': 'application/json'},
        body: JSON.stringify({
          query: trimmed,
          editionId,
          href,
          offset,
          screenRevision,
          pendingTurnId: pendingTurnId ?? null,
          temporaryChapterHref: !pendingTurnId && tempChapter ? tempChapter : null,
          targetDisplayId: selectedDisplay || null,
          operationId: crypto.randomUUID(),
        }),
        signal: AbortSignal.timeout(9000),
      })
      if (!response.ok) {
        setError(response.status === 409 ? 'The screen changed before selection completed. Ask again.' :
          'Could not complete the assistant turn.')
        return
      }
      const result = await response.json() as AssistantTurnResponse
      setTurn(result)
      setScreenRevision(rev => rev + 1)
      if (!pendingTurnId) setQuery('')
      if (result.receipt?.appliedWpm && onPaceChange) {
        onPaceChange(result.receipt.appliedWpm)
        setStatus(`Applied ${result.receipt.appliedWpm} WPM to your reading speed.`)
      }
    } catch {
      setError('Could not reach the server.')
    } finally {
      setBusy(false)
    }
  }

  async function presentCitation(citation: AssistantCitation) {
    if (!selectedDisplay || busy) return
    setBusy(true)
    setError('')
    setStatus('')
    try {
      const response = await fetch(new URL(`displays/${encodeURIComponent(selectedDisplay)}/presentation`, api), {
        method: 'POST',
        headers: {'Content-Type': 'application/json'},
        body: JSON.stringify({
          displayId: selectedDisplay,
          editionId: citation.editionId,
          componentKind: 'passage',
          title: 'Verified passage',
          quote: citation.quote,
          href: citation.href,
          start: citation.start,
          end: citation.end,
          draftText: draftText.trim(),
        }),
        signal: AbortSignal.timeout(7000),
      })
      if (!response.ok) {
        setError('Could not present this passage on the selected TV.')
        return
      }
      const next = await response.json() as DisplayPresentationView
      setPresentation(next)
      setSavedNoteRevision(undefined)
      setStatus('Sent passage to your selected TV.')
    } catch {
      setError('Could not reach the server.')
    } finally {
      setBusy(false)
    }
  }

  async function savePresentationDraft() {
    if (!presentation || busy) return
    setBusy(true)
    setError('')
    setStatus('')
    try {
      const response = await fetch(
        new URL(`displays/${encodeURIComponent(presentation.displayId)}/presentation/save-draft`, api),
        {
          method: 'POST',
          headers: {'Content-Type': 'application/json'},
          body: JSON.stringify({
            operationId: crypto.randomUUID(),
            draftText: draftText.trim() || presentation.draftText,
          }),
          signal: AbortSignal.timeout(7000),
        },
      )
      if (!response.ok) {
        setError('Could not save the TV draft as a study note.')
        return
      }
      const saved = await response.json() as { id: string; revision: number }
      setSavedNoteRevision(saved.revision)
      setStatus(`Saved TV draft as study note (revision ${saved.revision}).`)
    } catch {
      setError('Could not reach the server.')
    } finally {
      setBusy(false)
    }
  }

  async function undoSavedDraft() {
    if (!presentation || savedNoteRevision === undefined || busy) return
    setBusy(true)
    setError('')
    setStatus('')
    try {
      const response = await fetch(
        new URL(`displays/${encodeURIComponent(presentation.displayId)}/presentation/undo`, api),
        {
          method: 'POST',
          headers: {'Content-Type': 'application/json'},
          body: JSON.stringify({
            expectedRevision: savedNoteRevision,
            operationId: crypto.randomUUID(),
          }),
          signal: AbortSignal.timeout(7000),
        },
      )
      if (response.status === 409) {
        setError('The note was edited elsewhere. Review it in Study notes instead of undoing.')
        return
      }
      if (!response.ok) {
        setError('Could not undo the saved note.')
        return
      }
      const updated = await response.json() as { revision: number }
      setSavedNoteRevision(updated.revision)
      setStatus(`Undid draft reflection (now revision ${updated.revision}).`)
    } catch {
      setError('Could not reach the server.')
    } finally {
      setBusy(false)
    }
  }

  async function dismissPresentation() {
    if (!presentation || busy) return
    setBusy(true)
    setError('')
    setStatus('')
    try {
      const response = await fetch(
        new URL(`displays/${encodeURIComponent(presentation.displayId)}/presentation`, api),
        {method: 'DELETE', signal: AbortSignal.timeout(7000)},
      )
      if (!response.ok) {
        setError('Could not dismiss the TV presentation.')
        return
      }
      setPresentation(undefined)
      setSavedNoteRevision(undefined)
      setStatus('Dismissed passage from TV.')
    } catch {
      setError('Could not reach the server.')
    } finally {
      setBusy(false)
    }
  }

  if (!open) {
    return <HStack gap={2}>
      <Button label="Reading assistant" variant="secondary" onClick={() => setOpen(true)} />
    </HStack>
  }

  return <Card variant="elevated" padding={5}>
    <VStack gap={4}>
      <HStack gap={2} hAlign="between" vAlign="center" wrap="wrap">
        <VStack gap={1}>
          <Text type="label" color="accent">Grounded &amp; spoiler-safe</Text>
          <Heading level={3} type="title-2">Reading assistant</Heading>
        </VStack>
        <Button label="Hide" variant="ghost" onClick={() => setOpen(false)} />
      </HStack>
      <Text type="supporting" color="secondary">
        Ask about passages you have read, or type a deterministic command like “set pace to 320”.
      </Text>
      <form onSubmit={event => { event.preventDefault(); void submitTurn(query) }}>
        <VStack gap={3}>
          <TextInput label="Ask Jeff or enter a command" value={query} onChange={setQuery} />
          {sections.length > 1 && <VStack gap={1}>
            <Text type="supporting" color="secondary">Optional one-turn chapter scope (never moves your bookmark):</Text>
            <RadioList aria-label="Temporary chapter scope" value={tempChapter} onChange={setTempChapter}>
              <RadioListItem value="" label="Confirmed reading scope only" />
              {sections.slice(0, 6).map((section, idx) => (
                <RadioListItem key={section.href} value={section.href} label={`Section ${idx + 1} (${section.href})`} />
              ))}
            </RadioList>
          </VStack>}
          <HStack gap={2} wrap="wrap">
            <Button label="Ask assistant" type="submit" variant="primary" isDisabled={busy || !query.trim()} />
          </HStack>
        </VStack>
      </form>
      {error && <Text role="alert">{error}</Text>}
      {status && <Text role="status" color="accent">{status}</Text>}

      {turn && <VStack gap={3}>
        <Divider variant="subtle" />
        <VStack gap={1}>
          <Text type="label" color="accent">{turn.assistantName} · {turn.intent.replace(/_/g, ' ')}</Text>
          <Text>{turn.reply}</Text>
          {turn.usedTemporaryChapter && <Text type="supporting" color="secondary">
            Used one-turn scope: {turn.usedTemporaryChapter} (bookmark unchanged).
          </Text>}
        </VStack>

        {turn.pendingOptions.length > 0 && <HStack gap={2} wrap="wrap">
          {turn.pendingOptions.map(option => (
            <Button
              key={option.optionId}
              label={`${option.ordinal}. ${option.label}`}
              variant="secondary"
              isDisabled={busy}
              onClick={() => void submitTurn(String(option.ordinal), turn.turnId)}
            />
          ))}
          <Button label="Cancel selection" variant="ghost" isDisabled={busy}
            onClick={() => void submitTurn('cancel', turn.turnId)} />
        </HStack>}

        {turn.citations.length > 0 && <VStack gap={3}>
          {devices.length > 0 && <VStack gap={2}>
            <Text type="label" color="secondary">Present to paired TV</Text>
            <RadioList aria-label="Target TV display" value={selectedDisplay} onChange={setSelectedDisplay}>
              {devices.map(device => (
                <RadioListItem key={device.id} value={device.id} label={device.name} />
              ))}
            </RadioList>
            <TextArea label="Optional reflection draft for TV" value={draftText} onChange={setDraftText} />
          </VStack>}
          {turn.citations.map((citation, idx) => (
            <Card key={`${citation.href}:${citation.start}:${idx}`} variant="subtle" padding={4}>
              <VStack gap={2}>
                <Text type="supporting" color="secondary">
                  {citation.href} · UTF-16 {citation.start}–{citation.end}
                </Text>
                <Text>“{citation.quote}”</Text>
                {selectedDisplay && <HStack gap={2}>
                  <Button label="Present on TV" variant="secondary" isDisabled={busy}
                    onClick={() => void presentCitation(citation)} />
                </HStack>}
              </VStack>
            </Card>
          ))}
        </VStack>}
      </VStack>}

      {presentation && <Card variant="subtle" padding={4}>
        <VStack gap={2}>
          <Text type="label" color="accent">Active on TV · rev {presentation.revision}</Text>
          <Text>{presentation.title}: “{presentation.quote}”</Text>
          <HStack gap={2} wrap="wrap">
            <Button label="Save draft as note" variant="primary" isDisabled={busy}
              onClick={() => void savePresentationDraft()} />
            {savedNoteRevision !== undefined && <Button label="Undo saved note" variant="secondary"
              isDisabled={busy} onClick={() => void undoSavedDraft()} />}
            <Button label="Dismiss from TV" variant="ghost" isDisabled={busy}
              onClick={() => void dismissPresentation()} />
          </HStack>
        </VStack>
      </Card>}
    </VStack>
  </Card>
}
