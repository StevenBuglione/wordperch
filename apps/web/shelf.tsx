import { useEffect, useLayoutEffect, useRef, useState, type FormEvent } from 'react'
import { Button } from '@astryxdesign/core/Button'
import { Divider } from '@astryxdesign/core/Divider'
import { HStack, Section, VStack } from '@astryxdesign/core/Layout'
import { Heading, Text } from '@astryxdesign/core/Text'
import { TextInput } from '@astryxdesign/core/TextInput'
import { Thumbnail } from '@astryxdesign/core/Thumbnail'
import { List, ListItem } from '@astryxdesign/core/List'
import { readSection, sectionIndex, type OpenSection } from './reading-blocks'
import { publishCheckpoint } from './checkpoint-client'
import { SpeedReader } from './speed-reader'
import { trackReading } from './reading-evidence'
import { ManageDisplays, readPairingQuery, ShowOnDisplay } from './display-pairing'
import { SharedPlaybackPanel, sharedWpm, useSharedPlayback } from './shared-playback'
import { CheckpointRecovery } from './checkpoint-recovery'
import { StudyNotes, StudyPrompt } from './study-prompt'
import { EditionEnrichmentsPanel, ShelfMetadataPanel } from './metadata-workflow'
import { NotebookSearchPanel, ReadingAssistantPanel } from './assistant-notebook'
import { DEFAULT_WPM } from '../../src/reader'
import { applyCheckpointResult, cachedReaderLease, rememberReader, removeOfflineReader, renewOfflineLease, revokeOfflineEdition, savedBooks, savedReadingSpeed, saveOfflineBook, saveReadingSpeed, type OfflineBook, type PendingCheckpoint } from './offline'
import type { components } from './setup.generated'

type Reader = components['schemas']['Reader']
type Copy = components['schemas']['ReadingCopy']
type Checkpoint = components['schemas']['Checkpoint']
type Page = components['schemas']['Shelf']

export function ReaderShelf({ api, offline, reconnect }: { api: URL; offline: boolean; reconnect: () => void }) {
  const [reader, setReader] = useState<Reader>()
  const [leaseExpiry, setLeaseExpiry] = useState(0)
  const [leaseExpired, setLeaseExpired] = useState(false)
  const [checked, setChecked] = useState(false)
  const [key, setKey] = useState('')
  const [invitation, setInvitation] = useState('')
  const [showInvitation, setShowInvitation] = useState(false)
  const [search, setSearch] = useState('')
  const [query, setQuery] = useState('')
  const [history, setHistory] = useState<string[]>([])
  const [shelf, setShelf] = useState<Page>()
  const [readerCapabilities, setReaderCapabilities] = useState<components['schemas']['ReaderCapabilities']>()
  const [error, setError] = useState('')
  const [pending, setPending] = useState(false)
  const [downloads, setDownloads] = useState<OfflineBook[]>([])
  const [copyId, setCopyId] = useState('')
  const [downloading, setDownloading] = useState(false)
  const [syncing, setSyncing] = useState(false)
  const [copy, setCopy] = useState<(Copy & {sections: OpenSection[]})>()
  const [publication, setPublication] = useState<components['schemas']['PublicationMetadata']>()
  const [sectionText, setSectionText] = useState('')
  const [speedReading, setSpeedReading] = useState(false)
  const [startSpeed, setStartSpeed] = useState(DEFAULT_WPM)
  const [sectionPending, setSectionPending] = useState(false)
  const fetchingSection = useRef<AbortController | null>(null)
  const [spine, setSpine] = useState(0)
  const [offset, setOffset] = useState(0)
  const [checkpoint, setCheckpoint] = useState<Checkpoint>()
  const [saveStatus, setSaveStatus] = useState('')
  const [saving, setSaving] = useState(false)
  const saveRequest = useRef<PendingCheckpoint | null>(null)
  const [opening, setOpening] = useState<string>()
  const [selecting, setSelecting] = useState(false)
  const [selectedBooks, setSelectedBooks] = useState<Map<string, string>>(() => new Map())
  const preparation = useRef<AbortController | null>(null)

  const displayPosition = useRef<{href: string; offset: number}>(undefined)
  const [startingShared, setStartingShared] = useState(false)
  const shared = useSharedPlayback(new URL(`editions/${encodeURIComponent(copy?.editionId ?? '')}/shared-reading`, api).href,
    'web', Boolean(copy && reader && !offline), startingShared)
  useEffect(() => { setStartingShared(false) }, [copy?.editionId])
  useLayoutEffect(() => {
    const section = copy?.sections[spine]
    displayPosition.current = sectionPending || !section ? undefined : {href: section.href, offset}
  }, [copy, spine, offset, sectionPending])

  useEffect(() => {
    setPublication(undefined)
    if (!copy || offline) return
    const abort = new AbortController()
    const url = new URL(`editions/${encodeURIComponent(copy.editionId)}/publication`, api)
    void fetch(url, {signal: abort.signal}).then(async response => {
      if (response.status === 200) setPublication(await response.json())
    }).catch(() => {})
    return () => abort.abort()
  }, [api, copy, offline])

  useEffect(() => () => { preparation.current?.abort(); fetchingSection.current?.abort() }, [])

  useEffect(() => {
    const abort = new AbortController()
    async function restore() {
      try {
        if (offline) {
          const lease = await cachedReaderLease(api)
          if (abort.signal.aborted) return
          setLeaseExpiry(lease?.expires ?? 0)
          setLeaseExpired(Boolean(lease && lease.expires <= Date.now()))
          setReader(lease && lease.expires > Date.now() ? lease.reader : undefined)
          return
        }
        const response = await fetch(new URL('me', api), {signal: abort.signal})
        if (response.ok) {
          const profile: Reader | components['schemas']['Owner'] = await response.json()
          if (profile.role === 'reader') {
            await rememberReader(api, profile).catch(() => {})
            if (!abort.signal.aborted) setReader(profile)
          } else await removeOfflineReader(api).catch(() => {})
        } else if (response.status === 401) {
          if (!abort.signal.aborted) {
            setReader(undefined)
            setDownloads([])
            setCopy(undefined)
            setSectionText('')
            await removeOfflineReader(api).catch(() => {})
          }
        }
      } catch {
        if (!abort.signal.aborted) setError('Cannot reach the server.')
      } finally {
        if (!abort.signal.aborted) setChecked(true)
      }
    }
    void restore()
    return () => abort.abort()
  }, [api, offline])

  useEffect(() => {
    if (!offline || leaseExpiry === 0) return
    function expire() {
      if (Date.now() < leaseExpiry) return
      setLeaseExpired(true)
      setReader(undefined)
      setDownloads([])
      setCopy(undefined)
      setSectionText('')
      setSpeedReading(false)
      saveRequest.current = null
    }
    expire()
    const timer = window.setTimeout(expire, Math.max(0, leaseExpiry - Date.now()))
    document.addEventListener('visibilitychange', expire)
    return () => {
      window.clearTimeout(timer)
      document.removeEventListener('visibilitychange', expire)
    }
  }, [leaseExpiry, offline])

  useEffect(() => {
    if (!reader) return
    let live = true
    void savedBooks(api, reader).then(books => { if (live) setDownloads(books) }).catch(() => {})
    return () => { live = false }
  }, [api, reader])

  useEffect(() => {
    if (!reader || offline) return
    const activeReader = reader
    const abort = new AbortController()
    const url = new URL('books', api)
    const request = new URLSearchParams({query})
    const cursor = history.at(-1)
    if (cursor) request.set("cursor", cursor)
    url.search = request.toString()
    setShelf(undefined)
    setReaderCapabilities(undefined)
    setError('')
    async function load() {
      try {
        const response = await fetch(url, {signal: abort.signal})
        if (abort.signal.aborted) return
        if (response.status === 401) {
          setReader(undefined)
          setDownloads([])
          void removeOfflineReader(api).catch(() => {})
          setError('Your Kavita access changed. Sign in with a current Auth Key.')
        } else if (response.ok) {
          const result: Page = await response.json()
          if (abort.signal.aborted) return
          setSyncing(true)
          try {
            const permissions = await fetch(new URL('reader/capabilities', api), {signal: abort.signal})
            if (permissions.ok && !abort.signal.aborted) setReaderCapabilities(await permissions.json())
            const local = await savedBooks(api, activeReader, true)
            let checkedPermissions = true
            for (const book of local) {
              if (abort.signal.aborted) return
              const edition = encodeURIComponent(book.copy.editionId)
              const permission = await fetch(new URL(`editions/${edition}/manifest`, api), {signal: abort.signal})
              if (permission.status === 403 || permission.status === 404) {
                await revokeOfflineEdition(api, activeReader, book.copy.editionId)
                continue
              }
              if (!permission.ok) {
                checkedPermissions = false
                continue
              }
              if (!book.pending || book.conflict) continue
              const result = await publishCheckpoint(api, activeReader.id, book.copy.editionId, book.pending, abort.signal)
              if (abort.signal.aborted) return
              await applyCheckpointResult(api, activeReader, book.copy.editionId, book.pending.id, result)
            }
            if (checkedPermissions && !abort.signal.aborted) await renewOfflineLease(api, activeReader)
            if (!abort.signal.aborted) setDownloads(await savedBooks(api, activeReader))
          } catch {
            // Keep the pending checkpoint if the request is interrupted or storage becomes unavailable.
          } finally {
            if (!abort.signal.aborted) setSyncing(false)
          }
          if (!abort.signal.aborted) setShelf(result)
        } else if (response.status === 409) {
          setError('The saved account no longer matches Kavita. Contact the instance owner to review the connection.')
        } else if (response.status === 422 && cursor) {
          setHistory([])
        } else {
          setError('Kavita is unavailable or denied access to this catalog.')
        }
      } catch {
        if (!abort.signal.aborted) setError('Cannot reach the server.')
      }
    }
    void load()
    return () => abort.abort()
  }, [api, history, offline, query, reader])

  async function signIn(event: FormEvent) {
    event.preventDefault()
    if (pending) return
    setError('')
    setPending(true)
    try {
      const request: components['schemas']['SignInRequest'] = {
        key: key.trim(), ...(showInvitation && invitation.trim() ? {invitation: invitation.trim()} : {}),
      }
      const response = await fetch(new URL('auth/kavita', api), {
        method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify(request),
      })
      if (!response.ok) {
        setError(response.status === 401 ? 'Kavita rejected that Auth Key.' :
          response.status === 403 ? 'Use a current invitation for your exact Kavita username. Ask the instance owner for a new code.' :
          response.status === 409 ? 'WordPerch could not match this key to your saved account. Contact the instance owner to review the Kavita connection.' :
          response.status === 429 ? 'Too many sign-in attempts. Wait a minute and try again.' :
          'Cannot sign in. Check the Auth Key and confirm that Kavita is reachable.')
        return
      }
      setKey('')
      setInvitation('')
      setShowInvitation(false)
      const signedIn: Reader = await response.json()
      await rememberReader(api, signedIn).catch(() => {})
      setReader(signedIn)
    } catch {
      setError('Cannot reach the server.')
    } finally {
      setPending(false)
    }
  }

  async function signOut() {
    try {
      if (!offline) {
        const response = await fetch(new URL('auth/logout', api), {method: 'POST'})
        if (!response.ok) throw new Error()
      }
      await removeOfflineReader(api)
      setDownloads([])
      preparation.current?.abort()
      fetchingSection.current?.abort()
      setSectionText('')
      setSpeedReading(false)
      setCopy(undefined)
      setOpening(undefined)
      setShelf(undefined)
      setError('')
      setQuery('')
      setSearch('')
      setHistory([])
      setSelecting(false)
      setSelectedBooks(new Map())
      setReader(undefined)
    } catch {
      setError('Could not sign out. Try again.')
    }
  }

  async function openBook(book: Page['books'][number]) {
    preparation.current?.abort()
    const abort = new AbortController()
    preparation.current = abort
    setOpening(book.title)
    setCopyId(book.id)
    setError('')
    try {
      const response = await fetch(new URL(`books/${encodeURIComponent(book.id)}/prepare`, api), {
        method: 'POST', signal: abort.signal,
      })
      if (abort.signal.aborted) return
      if (!response.ok) {
        setError(response.status === 403 ? 'Your Kavita account can browse this book but cannot download it.' :
          response.status === 409 ? 'This item has several possible editions. Open it in Kavita to choose an edition.' :
          response.status === 422 ? 'This file cannot be read as a supported EPUB.' : 'Could not open the book.')
        return
      }
      const result: Copy = await response.json()
      if (abort.signal.aborted) return
      const editionPath = `editions/${encodeURIComponent(result.editionId)}`
      const [manifest, progress] = await Promise.all([
        fetch(new URL(`${editionPath}/manifest`, api), {signal: abort.signal}),
        fetch(new URL(`${editionPath}/progress`, api), {signal: abort.signal}),
      ])
      if (!manifest.ok || !progress.ok) throw new Error('Edition manifest unavailable')
      const sections = sectionIndex(result, await manifest.json())
      const saved: Checkpoint | undefined = progress.status === 200 ? await progress.json() : undefined
      const downloaded = downloads.find(item => item.copy.editionId === result.editionId)
      const local = downloaded?.pending
      const position = local ?? saved
      const savedIndex = position ? sections.findIndex(resource => resource.href === position.href) : -1
      const first = savedIndex >= 0 ? savedIndex : sections.findIndex(resource => resource.length > 0)
      if (first < 0) throw new Error('No readable section')
      const text = await readSection(api, result.editionId, sections[first], abort.signal)
      if (abort.signal.aborted) return
      setSpine(first)
      setSectionText(text)
      setOffset(savedIndex >= 0 ? position!.offset : 0)
      setCheckpoint(saved)
      setSaveStatus(downloaded?.conflict
        ? 'Another device saved a position. Choose Resume saved position or save this spot again.'
        : local ? 'This position has not synced yet. Save it to sync with the server.' : '')
      saveRequest.current = downloaded?.conflict ? null : local ?? null
      setCopy({...result, sections})
    } catch {
      if (!abort.signal.aborted) setError('Could not read the downloaded text. Check the connection and try again.')
    } finally {
      if (preparation.current === abort) {
        preparation.current = null
        setOpening(undefined)
      }
    }
  }

  function chooseSelectedWord() {
    const selection = window.getSelection()
    if (!selection?.rangeCount || selection.isCollapsed || !copy) {
      setSaveStatus('Select a word or passage in the book, then choose Mark selected word.')
      return
    }
    const range = selection.getRangeAt(0)
    const paragraph = (node: Node) => (node instanceof HTMLElement ? node : node.parentElement)
      ?.closest<HTMLElement>('[data-reader-offset]')
    const container = paragraph(range.startContainer)
    const end = paragraph(range.endContainer)
    if (!container || !end || !container.closest('[data-reading-text]')?.contains(end)) {
      setSaveStatus('Select text inside this section.')
      return
    }
    const prefix = document.createRange()
    prefix.selectNodeContents(container)
    prefix.setEnd(range.startContainer, range.startOffset)
    const selected = Number(container.dataset.readerOffset) + prefix.toString().length
    const source = sectionText
    if (!Number.isSafeInteger(selected) || selected < offset || selected >= source.length) return
    setOffset(selected)
    setSaveStatus('Selected position. Save it to resume here.')
    selection.removeAllRanges()
  }

  async function savePosition(position = offset) {
    if (!copy || !reader || saving) return
    if (offline && Date.now() >= leaseExpiry) return
    const resource = copy.sections[spine]
    let request = saveRequest.current
    if (!request || request.href !== resource.href || request.offset !== position) {
      request = {id: crypto.randomUUID(), href: resource.href, offset: position, base: checkpoint?.revision}
      saveRequest.current = request
    }
    if (offline) {
      const book = downloads.find(item => item.copy.editionId === copy.editionId)
      if (!book) return
      setSaving(true)
      try {
        const local = {...book, pending: request, conflict: false}
        await saveOfflineBook(api, reader, local)
        setDownloads(await savedBooks(api, reader))
        setSaveStatus('Position saved on this device. Reconnect to sync it.')
      } catch {
        setSaveStatus('Could not store the offline position.')
      } finally {
        setSaving(false)
      }
      return
    }
    setSaving(true)
    setSaveStatus('')
    try {
      const result = await publishCheckpoint(api, reader.id, copy.editionId, request)
      if (result.kind === 'conflict') {
        setCheckpoint(result.current)
        saveRequest.current = null
        if (reader) {
          await applyCheckpointResult(api, reader, copy.editionId, request.id, result)
          setDownloads(await savedBooks(api, reader))
        }
        setSaveStatus('Another device saved a position. Choose Resume saved position or save this spot again.')
      } else if (result.kind === 'saved') {
        setCheckpoint(result.current)
        saveRequest.current = null
        if (reader) {
          const book = downloads.find(item => item.copy.editionId === copy.editionId)
          if (book) {
            await saveOfflineBook(api, reader, {...book, checkpoint: result.current, pending: undefined, conflict: false})
            setDownloads(await savedBooks(api, reader))
          }
        }
        setSaveStatus('Reading position saved.')
      } else {
        setSaveStatus('The server could not save this position. Try again.')
      }
    } catch {
      setSaveStatus('Could not confirm the save. Try again to check this position.')
    } finally {
      setSaving(false)
    }
  }

  async function downloadCopy() {
    if (!reader || !copy || offline || downloading) return
    const abort = new AbortController()
    fetchingSection.current = abort
    setDownloading(true)
    setSaveStatus(`Downloading section 1 of ${copy.sections.length}…`)
    try {
      const sections: string[] = []
      for (const [index, section] of copy.sections.entries()) {
        setSaveStatus(`Downloading section ${index + 1} of ${copy.sections.length}…`)
        sections.push(await readSection(api, copy.editionId, section, abort.signal))
      }
      if (abort.signal.aborted) return
      const item: OfflineBook = {bookId: copyId, copy, sections, checkpoint}
      await saveOfflineBook(api, reader, item)
      setDownloads(await savedBooks(api, reader))
      setSaveStatus('Book saved for offline reading.')
    } catch {
      if (abort.signal.aborted) setSaveStatus('Download cancelled.')
      else setSaveStatus('Could not save the book offline. Space may be full. Sign out to clear downloads on this device.')
    } finally {
      if (fetchingSection.current === abort) fetchingSection.current = null
      setDownloading(false)
    }
  }

  function openDownload(book: OfflineBook) {
    if (offline && Date.now() >= leaseExpiry) return
    const position = book.pending ?? book.checkpoint
    const index = position ? book.copy.sections.findIndex(item => item.href === position.href) : -1
    const first = index >= 0 ? index : book.sections.findIndex(Boolean)
    if (first < 0) return
    setCopyId(book.bookId)
    setCopy(book.copy)
    setSpine(first)
    setSectionText(book.sections[first])
    setOffset(index >= 0 ? position!.offset : 0)
    setCheckpoint(book.checkpoint)
    saveRequest.current = book.pending ?? null
    setSaveStatus(book.pending ? 'This position has not synced yet.' : '')
  }

  async function resumeSavedPosition() {
    if (!copy || !checkpoint || !reader) return
    const index = copy.sections.findIndex(item => item.href === checkpoint.href)
    if (index < 0) return
    const book = downloads.find(item => item.copy.editionId === copy.editionId)
    if (book?.pending && book.conflict && !offline) {
      try {
        await applyCheckpointResult(api, reader, copy.editionId, book.pending.id, {kind: 'saved', current: checkpoint})
        setDownloads(await savedBooks(api, reader))
        saveRequest.current = null
      } catch {
        setSaveStatus('Could not accept the saved position. Try again.')
        return
      }
    }
    await showSection(index, checkpoint.offset)
  }

  async function showSection(index: number, at: number) {
    if (!copy || sectionPending || saving || downloading) return
    if (offline) {
      if (Date.now() >= leaseExpiry) return
      const book = downloads.find(item => item.copy.editionId === copy.editionId)
      if (!book) return
      setSectionText(book.sections[index])
      setOffset(at)
      setSpine(index)
      return
    }
    fetchingSection.current?.abort()
    const abort = new AbortController()
    fetchingSection.current = abort
    setSectionPending(true)
    try {
      const text = await readSection(api, copy.editionId, copy.sections[index], abort.signal)
      if (abort.signal.aborted) return
      setSectionText(text)
      setSpine(index)
      setOffset(at)
      setSaveStatus('')
    } catch {
      if (!abort.signal.aborted) setSaveStatus('Could not load that section. Try again.')
    } finally {
      if (fetchingSection.current === abort) {
        fetchingSection.current = null
        setSectionPending(false)
      }
    }
  }

  if (copy && reader) {
    if (!offline && startingShared && !sectionPending && !speedReading) {
      async function closeSharedReading(activeCopy: Copy & {sections: OpenSection[]}) {
        if (shared.writer && shared.snapshot?.playing && !shared.checkpointConflict && !await shared.command('pause')) return
        if (!await shared.stop()) return
        setStartingShared(false)
        try {
          const saved = await fetch(new URL(`editions/${encodeURIComponent(activeCopy.editionId)}/progress`, api),
            {signal: AbortSignal.timeout(5000)})
          if (saved.status !== 200) return
          const position = await saved.json() as Checkpoint
          const next = activeCopy.sections.findIndex(section => section.href === position.href)
          if (next < 0) return
          setCheckpoint(position)
          await showSection(next, position.offset)
        } catch { setSaveStatus('Could not reload your saved position.') }
      }
      return <Section><VStack gap={4}>
        <Button label="Back to the book" variant="ghost" isDisabled={shared.busy} onClick={() => {
          if (shared.writer && shared.snapshot?.playing) {
            void shared.command('pause')?.then(paused => { if (paused) setStartingShared(false) })
          } else setStartingShared(false)
        }} />
        <SharedPlaybackPanel playback={shared} actor="web" onClose={() => void closeSharedReading(copy)} />
        {!shared.snapshot && <Text role="status">{shared.message || (shared.busy ? 'Connecting to TV…' : 'Shared reading has ended or is unavailable.')}</Text>}
      </VStack></Section>
    }
    if (speedReading) return <Section>
      <SpeedReader text={sectionText} offset={offset} initialWpm={startSpeed} saving={saving} status={saveStatus}
        startEvidence={offline ? undefined : start => trackReading(api, copy.editionId, copy.sections[spine].href,
          start, checkpoint?.revision ?? 0)}
        onSpeed={wpm => { void saveReadingSpeed(api, reader, wpm).catch(() => setSaveStatus('Could not save the reading speed on this device.')) }}
        onPause={position => void savePosition(position)} onDone={position => {
          setOffset(position)
          setSpeedReading(false)
        }} />
    </Section>
    const nav = (step: number) => {
      for (let index = spine + step; index >= 0 && index < copy.sections.length; index += step) {
        if (copy.sections[index].length > 0) {
          void showSection(index, 0)
          return
        }
      }
    }
    let paragraphOffset = offset
    const paragraphs = sectionText.slice(offset).split('\n\n').map(text => {
      const start = paragraphOffset
      paragraphOffset += text.length + 2
      return {start, text}
    })
    return <Section><VStack gap={4}>
      <HStack gap={2} hAlign="between" vAlign="center" wrap="wrap">
        <Button label="Back to library" variant="ghost" isDisabled={saving || sectionPending || downloading} onClick={() => setCopy(undefined)} />
        <Button label="Sign out" variant="ghost" isDisabled={saving || sectionPending || downloading} onClick={() => void signOut()} />
      </HStack>
      <VStack gap={1}>
        <Text type="label" color="accent">Now reading · Section {spine + 1} of {copy.sections.length}</Text>
        <Heading level={2} type="display-1">{copy.title}</Heading>
        {publication?.creators.length ? <Text type="large" color="secondary">{publication.creators.join(', ')}</Text> : null}
      </VStack>
      <Text type="supporting" color="secondary">Section {spine + 1} of {copy.sections.length}</Text>
      <Divider variant="subtle" />
      <HStack gap={2} wrap="wrap">
        <Button label="Mark selected word" variant="ghost" onClick={chooseSelectedWord} isDisabled={saving || sectionPending || downloading} />
        <Button label="Speed reader" variant="secondary" onClick={() => {
          setSaveStatus('')
          void savedReadingSpeed(api, reader).catch(() => undefined).then(value => {
            setStartSpeed(value ?? DEFAULT_WPM)
            setSpeedReading(true)
          })
        }}
          isDisabled={saving || sectionPending || downloading || !sectionText} />
        <Button label="Save reading position" onClick={() => void savePosition()}
          isDisabled={saving || sectionPending || downloading} />
        {!offline && <Button label="Download for offline" variant="secondary" onClick={() => void downloadCopy()}
          isDisabled={downloading || saving || sectionPending} />}
        {!offline && <Button label="Download EPUB file" variant="ghost"
          href={new URL(`editions/${encodeURIComponent(copy.editionId)}/content`, api).href}
          isDisabled={downloading || saving || sectionPending} />}
        {!offline && publication && <Button label="Export publication details" variant="ghost"
          href={new URL(`editions/${encodeURIComponent(copy.editionId)}/publication/export`, api).href} />}
        {checkpoint && <Button label="Resume saved position" variant="secondary"
          isDisabled={saving || sectionPending || downloading} onClick={() => void resumeSavedPosition()} />}
      </HStack>
      {sectionPending && <Text role="status">Loading section…</Text>}
      {downloading && <Button label="Cancel download" variant="ghost" onClick={() => fetchingSection.current?.abort()} />}
      {saveStatus && <Text role="status">{saveStatus}</Text>}
      {!offline && sectionText && <>
        {shared.snapshot && <Button label="Return to shared reading" variant="secondary" onClick={() => setStartingShared(true)} />}
        {!shared.snapshot && <ShowOnDisplay key={`display/${copy.editionId}`} api={api} edition={copy.editionId}
          currentPosition={() => displayPosition.current} onShared={deviceId => {
            const position = displayPosition.current
            if (!position) return
            setStartingShared(true)
            void savedReadingSpeed(api, reader).catch(() => undefined).then(wpm => shared.start({
              deviceId, ...position, wpm: sharedWpm(wpm ?? DEFAULT_WPM),
            }))
          }} />}
      </>}
      {!offline && sectionText && <StudyPrompt key={`${copy.editionId}/${spine}`} api={api} edition={copy.editionId} href={copy.sections[spine].href} />}
      {!offline && sectionText && <ReadingAssistantPanel
        key={`assistant/${copy.editionId}`}
        api={api}
        editionId={copy.editionId}
        href={copy.sections[spine].href}
        offset={offset}
        sections={copy.sections}
        onPaceChange={wpm => {
          setStartSpeed(wpm)
          void saveReadingSpeed(api, reader, wpm).catch(() => {})
        }}
      />}
      {!offline && <EditionEnrichmentsPanel key={`enrich/${copy.editionId}`} api={api} edition={copy.editionId} />}
      {!offline && <StudyNotes key={`notes/${copy.editionId}`} api={api} edition={copy.editionId} />}
      {!offline && <CheckpointRecovery key={`recovery/${copy.editionId}`} api={api} edition={copy.editionId} checkpoint={checkpoint}
        onRestored={setCheckpoint} />}
      <article data-reading-text><VStack gap={2}>{paragraphs.map(paragraph =>
        <Text key={paragraph.start} as="p" data-reader-offset={paragraph.start}>{paragraph.text}</Text>
      )}</VStack></article>
      <HStack gap={2} wrap="wrap">
        <Button label="Previous section" variant="secondary" onClick={() => nav(-1)}
          isDisabled={downloading || sectionPending || saving || !copy.sections.slice(0, spine).some(item => item.length > 0)} />
        <Button label="Next section" variant="secondary" onClick={() => nav(1)}
          isDisabled={downloading || sectionPending || saving || !copy.sections.slice(spine + 1).some(item => item.length > 0)} />
      </HStack>
    </VStack></Section>
  }

  const pendingPairCode = readPairingQuery()
  return <Section><VStack gap={4}>
    <VStack gap={1}>
      <Text type="label" color="accent">{reader ? 'Your private collection' : 'Private reader access'}</Text>
      <Heading level={2} type="display-1">{reader ? 'Library' : 'Reader sign-in'}</Heading>
    </VStack>
    {error && <Text role="alert">{error}</Text>}
    {opening && <HStack gap={2} wrap="wrap">
      <Text role="status">Opening {opening}…</Text>
      <Button label="Cancel" variant="ghost" onClick={() => preparation.current?.abort()} />
    </HStack>}
    {!checked && <Text role="status">Checking reader session…</Text>}
    {checked && !reader && !offline && <form onSubmit={event => void signIn(event)}>
      <VStack gap={2}>
        {pendingPairCode && <Text role="status">Sign in to finish pairing your TV ({pendingPairCode}).</Text>}
        <Text>Use an Auth Key from your own Kavita account.</Text>
        <TextInput label="Kavita Auth Key" type="password" value={key} onChange={setKey} isRequired autoComplete="off" />
        {showInvitation
          ? <TextInput label="Reader invitation code" type="password" value={invitation} onChange={setInvitation} autoComplete="off" />
          : <Button label="Use an invitation" type="button" variant="ghost" onClick={() => setShowInvitation(true)} />}
        <Button type="submit" label="Sign in" isDisabled={pending || !key.trim()} />
      </VStack>
    </form>}
    {offline && <HStack gap={2} wrap="wrap">
      <Text role="status">{leaseExpired ? 'Offline access expired. Reconnect to verify your library.' : 'Offline library'}</Text>
      <Button label="Reconnect" onClick={reconnect} />
    </HStack>}
    {reader && <>
      <HStack gap={2} wrap="wrap">
        <Text>Signed in as {reader.name}</Text>
        <Button variant="ghost" label="Sign out" onClick={() => void signOut()} />
      </HStack>
      {!offline && <ManageDisplays api={api} />}
      {!offline && <NotebookSearchPanel api={api} />}
      {!offline && readerCapabilities?.canRead !== false && <ShelfMetadataPanel
        api={api}
        selecting={selecting}
        selected={selectedBooks}
        onToggleSelect={() => setSelecting(previous => !previous)}
        onClearSelection={() => setSelectedBooks(new Map())} />}
      {offline && (downloads.length ? <List aria-label="Downloaded books">{downloads.map(book =>
        <ListItem label={book.copy.title} key={book.copy.editionId} onClick={() => openDownload(book)} />
      )}</List> : <Text role="status">No downloaded books.</Text>)}
      {!offline && <form onSubmit={event => { event.preventDefault(); setHistory([]); setQuery(search.trim()) }}>
        <HStack gap={2} vAlign="end" wrap="wrap">
          <TextInput label="Search books" type="search" value={search} onChange={setSearch} />
          <Button label="Search" type="submit" />
        </HStack>
      </form>}
      {!offline && !shelf && !error && <Text role="status">{syncing ? 'Syncing reading positions…' : 'Loading library…'}</Text>}
      {!offline && shelf && <>
        {readerCapabilities?.reason === 'download_denied' && <Text>
          This Kavita account can browse. Ask the library owner for download access to open books.
        </Text>}
        {shelf.books.length === 0 ? <Text role="status">No books found.</Text> :
          <List aria-label="Books">{shelf.books.map(book => {
            const isSelected = selectedBooks.has(book.id)
            return <ListItem key={book.id}
              startContent={<Thumbnail src={new URL(`books/${encodeURIComponent(book.id)}/cover`, api).href} alt={book.title} />}
              label={selecting ? `${isSelected ? '✓ ' : ''}${book.title}` : book.title}
              description={selecting ? `${book.library}${isSelected ? ' · Selected' : ''}` : book.library}
              onClick={readerCapabilities?.canRead === false ? undefined : () => {
                if (selecting) {
                  setSelectedBooks(previous => {
                    const next = new Map(previous)
                    if (next.has(book.id)) next.delete(book.id)
                    else next.set(book.id, book.title)
                    return next
                  })
                } else {
                  void openBook(book)
                }
              }} />
          })}</List>}
        {(history.length > 0 || shelf.nextCursor) && <HStack gap={2}>
          {history.length > 0 && <Button label="Previous page" variant="secondary" onClick={() => setHistory(history.slice(0, -1))} />}
          {shelf.nextCursor && <Button label="Next page" variant="secondary" onClick={() => setHistory([...history, shelf.nextCursor!])} />}
        </HStack>}
      </>}
    </>}
  </VStack></Section>
}
