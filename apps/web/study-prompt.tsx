import { useEffect, useState } from 'react'
import { Button } from '@astryxdesign/core/Button'
import { VStack } from '@astryxdesign/core/Layout'
import { Heading, Text } from '@astryxdesign/core/Text'
import { TextArea } from '@astryxdesign/core/TextArea'
import { DateTimeInput, type ISODateTimeString } from '@astryxdesign/core/DateTimeInput'
import { RadioList, RadioListItem } from '@astryxdesign/core/RadioList'
import { studyScheduleInstants } from './study-schedule-time'
import type { components } from './setup.generated'

type Status = components['schemas']['LocalProviderStatus']
type Question = components['schemas']['StudyPrompt']
type Job = components['schemas']['StudyJobStatus']
type Note = components['schemas']['StudyNote']
type Revision = components['schemas']['StudyNoteRevision']

export function StudyPrompt({ api, edition, href }: { api: URL; edition: string; href: string }) {
  const [status, setStatus] = useState<Status>()
  const [open, setOpen] = useState(false)
  const [submitting, setSubmitting] = useState(false)
  const [collection] = useState(() => new URL(`editions/${encodeURIComponent(edition)}/study-jobs/`, api))
  const [jobId, setJobId] = useState('')
  const [checking, setChecking] = useState(true)
  const [scheduledAt, setScheduledAt] = useState<number>()
  const [scheduleOpen, setScheduleOpen] = useState(false)
  const [scheduleTime, setScheduleTime] = useState<ISODateTimeString>()
  const [selectedInstant, selectInstant] = useState('')
  const instants = scheduleTime ? studyScheduleInstants(scheduleTime) : []
  const busy = checking || submitting || Boolean(jobId)
  const [error, setError] = useState('')
  const [question, setQuestion] = useState<Question>()
  const [completedJob, setCompletedJob] = useState('')
  const [noteSaved, setNoteSaved] = useState(false)
  const [explain, setExplain] = useState(false)

  useEffect(() => {
    const abort = new AbortController()
    void fetch(new URL('reader/local-provider', api), {signal: abort.signal}).then(async response => {
      if (response.ok) setStatus(await response.json() as Status)
    }).catch(() => {})
    return () => abort.abort()
  }, [api])

  useEffect(() => {
    if (!status?.enabled) return
    const abort = new AbortController()
    const latest = new URL(collection.href.replace(/\/$/, ''))
    latest.searchParams.set('href', href)
    void fetch(latest, {signal: AbortSignal.any([abort.signal, AbortSignal.timeout(7000)])}).then(async response => {
      if (response.status === 204) return
      if (!response.ok) throw new Error()
      const job: Job = await response.json()
      if (abort.signal.aborted) return
      if (job.state === 'queued' || job.state === 'running') {
        setScheduledAt(job.runAt)
        setJobId(job.id)
        setOpen(true)
      } else if (job.state === 'succeeded') {
        setCompletedJob(job.id)
        setQuestion(job.result)
      }
    }).catch(() => {
      if (!abort.signal.aborted) setError('Could not check for an existing question.')
    }).finally(() => {
      if (!abort.signal.aborted) setChecking(false)
    })
    return () => abort.abort()
  }, [collection, href, status?.enabled])

  useEffect(() => {
    if (!jobId) return
    const abort = new AbortController()
    let timer: number
    async function poll() {
      let delay = 1500
      try {
        const response = await fetch(new URL(jobId, collection), {signal: abort.signal})
        if ([401, 403, 404].includes(response.status)) {
          setError('This study question is no longer available.')
          setJobId('')
          return
        }
        if (!response.ok) throw new Error()
        const job: Job = await response.json()
        setScheduledAt(job.runAt)
        setError('')
        if (job.state === 'queued' && job.runAt) delay = Math.min(30_000, Math.max(delay, job.runAt * 1000 - Date.now()))
        if (job.state === 'succeeded') {
          setError('')
          setQuestion(job.result)
          setCompletedJob(job.id)
          setJobId('')
          return
        }
        if (job.state === 'failed' || job.state === 'cancelled') {
          setError(job.state === 'cancelled' ? 'Study question cancelled.' :
            job.reason === 'ungrounded_study_prompt' ? 'The model could not produce a verifiable quotation. Try again.' :
              'The generation attempt ended before a verified result was saved. You can try again.')
          setJobId('')
          return
        }
      } catch {
        if (abort.signal.aborted) return
        setError('Waiting to reconnect to your study question…')
      }
      if (!abort.signal.aborted) timer = window.setTimeout(() => void poll(), delay)
    }
    void poll()
    return () => { abort.abort(); window.clearTimeout(timer) }
  }, [collection, jobId])

  async function generate(runAt?: number) {
    setSubmitting(true)
    setScheduledAt(runAt)
    setError('')
    setQuestion(undefined)
    setCompletedJob('')
    setNoteSaved(false)
    setExplain(false)
    try {
      const body: components['schemas']['QueueStudyPrompt'] = {href, consent: true, operationId: crypto.randomUUID(), runAt}
      const response = await fetch(collection.href.replace(/\/$/, ''), {
        method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify(body),
        signal: AbortSignal.timeout(7000),
      })
      if (response.ok) { setJobId((await response.json() as Job).id); setScheduleOpen(false) }
      else if (response.status === 422) setError('Choose a time at least five seconds ahead and within 30 days.')
      else if (response.status === 409) setError('Read from the start of this section in the speed reader, then try again.')
      else if (response.status === 429) setError('The local model has a pending request. Try again shortly.')
      else if (response.status === 403 && runAt) setError('Ask the owner for scheduling access.')
      else setError('The local model is unavailable.')
    } catch {
      setError('Could not reach the local model.')
    } finally {
      setSubmitting(false)
    }
  }

  async function cancel() {
    const response = await fetch(new URL(jobId, collection), {method: 'DELETE', signal: AbortSignal.timeout(7000)}).catch(() => undefined)
    if (!response?.ok) {
      setError('Could not cancel the question. Try again.')
      return
    }
    const job: Job = await response.json()
    setQuestion(job.result)
    if (job.result) setCompletedJob(job.id)
    setJobId('')
    setError(job.state === 'cancelled' ? 'Study question cancelled.' : '')
  }

  async function saveNote() {
    try {
      const response = await fetch(new URL(`editions/${encodeURIComponent(edition)}/study-notes`, api), {
        method: 'POST', headers: {'Content-Type': 'application/json'},
        body: JSON.stringify({jobId: completedJob}), signal: AbortSignal.timeout(5000),
      })
      if (!response.ok) throw new Error()
      setNoteSaved(true)
    } catch {
      setError('Could not save this study note. Try again.')
    }
  }

  if (!status?.enabled) return null
  return <VStack gap={2}>
    <Button label={open ? 'Close study question' : 'Study question'} variant="ghost" onClick={() => setOpen(!open)} isDisabled={busy} />
    {open && <>
      <Heading level={3}>Review what you read</Heading>
      <Text>{status.ready ? `Generate a question from your confirmed reading with ${status.model} on this server.` :
        'The configured local model is unavailable.'}</Text>
      {busy && <Text role="status">{checking ? 'Checking for study questions…' : scheduledAt && scheduledAt > Date.now() / 1000
        ? `Scheduled for ${new Date(scheduledAt * 1000).toLocaleString()}.` : 'Generating a question…'}</Text>}
      {jobId && <Button label="Cancel question" variant="secondary" onClick={() => void cancel()} />}
      {error && <Text role="alert">{error}</Text>}
      {question && <>
        <Text>{question.question}</Text>
        <Button label={explain ? 'Hide source passage' : 'Show source passage'} variant="secondary" onClick={() => setExplain(!explain)} />
        {explain && <Text>“{question.quote}”</Text>}
        {completedJob && <Button label="Save study note" variant="ghost" isDisabled={noteSaved} onClick={() => void saveNote()} />}
        {noteSaved && <Text role="status">Saved to this book’s study notes.</Text>}
      </>}
      <Button label="Generate with local model" isDisabled={busy || !status.ready} onClick={() => void generate()} />
      {status.canSchedule && <Button label={scheduleOpen ? 'Hide scheduling' : 'Schedule a study question'} variant="secondary"
        isDisabled={busy || !status.ready} onClick={() => setScheduleOpen(!scheduleOpen)} />}
      {status.canSchedule && scheduleOpen && <form onSubmit={event => {
        event.preventDefault()
        if (!scheduleTime) { setError('Enter a date and time.'); return }
        if (!instants.length) {
          setError('That time does not occur in your device’s time zone. Choose another time.')
          return
        }
        const at = instants.length === 1 ? instants[0] : instants.find(instant => String(instant) === selectedInstant)
        if (at === undefined) { setError('Choose which occurrence of this time to use.'); return }
        void generate(at)
      }}><VStack gap={2}>
        <Text>Use the time on this device. The server will check your reading and model access again before it runs.</Text>
        <DateTimeInput label="Study question time" value={scheduleTime} onChange={value => {
          setScheduleTime(value)
          selectInstant('')
        }} isRequired />
        {instants.length > 1 && <RadioList label="This time occurs twice. Choose one." value={selectedInstant} onChange={selectInstant}>
          {instants.map(instant => <RadioListItem key={instant} value={String(instant)}
            label={new Date(instant * 1000).toLocaleTimeString([], {hour: 'numeric', minute: '2-digit', timeZoneName: 'shortOffset'})} />)}
        </RadioList>}
        <Button label="Schedule with local model" type="submit" isDisabled={busy || !scheduleTime} />
      </VStack></form>}
    </>}
  </VStack>
}


export function StudyNotes({ api, edition }: {api: URL; edition: string}) {
  const [notes, setNotes] = useState<Note[]>()
  const [error, setError] = useState(false)
  const endpoint = new URL(`editions/${encodeURIComponent(edition)}/study-notes`, api).href

  async function open() {
    setError(false)
    try {
      const response = await fetch(endpoint, {signal: AbortSignal.timeout(5000)})
      if (!response.ok) throw new Error()
      setNotes(await response.json())
    } catch {
      setError(true)
    }
  }

  return <VStack gap={2}>
    <Button label={notes ? 'Close study notes' : 'Study notes'} variant="ghost" onClick={() => notes ? setNotes(undefined) : void open()} />
    {error && <Text role="alert">Could not load the study notes.</Text>}
    {notes?.length === 0 && <Text>No saved study notes for this edition.</Text>}
    {notes?.map(note => <StudyNoteCard key={note.id} note={note} endpoint={`${endpoint}/${note.id}`}
      onUpdate={updated => setNotes(previous => previous?.map(item => item.id === updated.id ? updated : item))} />)}
  </VStack>
}

function StudyNoteCard({note, endpoint, onUpdate}: {note: Note; endpoint: string; onUpdate: (note: Note) => void}) {
  const [draft, setDraft] = useState<string>()
  const [history, setHistory] = useState<Revision[]>()
  const [message, setMessage] = useState('')
  const [busy, setBusy] = useState(false)
  const [conflicted, setConflicted] = useState(false)
  const revision = note.revision ?? 1

  async function refreshHistory(reload = false) {
    if (history && !reload) { setHistory(undefined); return }
    try {
      const result = await fetch(`${endpoint}/history`, {signal: AbortSignal.timeout(5000)})
      if (!result.ok) throw new Error()
      const entries: Revision[] = await result.json()
      setHistory(entries)
      if (reload && entries[0]) {
        const latest = entries[0]
        onUpdate({...note, revision: latest.revision, reflection: latest.reflection})
        setMessage('The latest revision is shown. Your draft is still in the editor.')
        setConflicted(false)
      }
    } catch { setMessage('Could not load revision history.') }
  }

  async function change(update: {reflection: string} | {restoreRevision: number}) {
    setBusy(true)
    setMessage('')
    const input: components['schemas']['StudyNoteChange'] = {revision, operationId: crypto.randomUUID(), ...update}
    const send = () => fetch(`${endpoint}/revisions`, {
      method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify(input),
      signal: AbortSignal.timeout(5000),
    })
    try {
      const result = await send().catch(() => send())
      if (result.status === 409) {
        setMessage('This note changed elsewhere. Load the latest revision before saving your draft.')
        setConflicted(true)
        return
      }
      if (!result.ok) throw new Error()
      onUpdate(await result.json())
      setDraft(undefined)
      setHistory(undefined)
      setMessage('Revision saved.')
    } catch { setMessage('Could not save the revision. Your draft is still in the editor.') }
    finally { setBusy(false) }
  }

  return <VStack gap={2}>
    <Heading level={3}>{note.question}</Heading>
    <Text>“{note.quote}”</Text>
    {note.reflection && note.reflection.split('\n').filter(Boolean).map((line, index) => <Text key={index}>{line}</Text>)}
    {draft === undefined ? <Button label={note.reflection ? 'Edit reflection' : 'Add a reflection'} variant="secondary"
      onClick={() => setDraft(note.reflection ?? '')} /> : <form onSubmit={event => {
      event.preventDefault()
      if (!busy && !conflicted) void change({reflection: draft})
    }}><VStack gap={2}>
      <TextArea label="Reflection" value={draft} onChange={setDraft} rows={4} maxLength={1800} />
      <Button label="Save reflection" type="submit" isDisabled={busy || conflicted} />
      <Button label="Discard draft" variant="ghost" isDisabled={busy} onClick={() => setDraft(undefined)} />
    </VStack></form>}
    {conflicted && <Button label="Load latest revision" variant="secondary" onClick={() => void refreshHistory(true)} />}
    {message && <Text role="status">{message}</Text>}
    <Button label={history ? 'Hide revision history' : 'Revision history'} variant="ghost" onClick={() => void refreshHistory()} />
    {history?.map(item => <VStack key={item.revision} gap={1}>
      <Text>Revision {item.revision}{item.restoredFrom ? ` · Restored from ${item.restoredFrom}` : ''}</Text>
      {item.reflection && <Text>{item.reflection}</Text>}
      {draft === undefined && item.revision < revision && <Button label={`Restore revision ${item.revision}`} variant="secondary"
        isDisabled={busy || conflicted} onClick={() => void change({restoreRevision: item.revision})} />}
    </VStack>)}
    <Button label="Download Markdown" variant="ghost" href={`${endpoint}/markdown`} />
  </VStack>
}
