import { useEffect, useMemo, useRef, useState } from 'react'
import { Button } from '@astryxdesign/core/Button'
import { Divider } from '@astryxdesign/core/Divider'
import { Card, HStack, VStack } from '@astryxdesign/core/Layout'
import { ProgressBar } from '@astryxdesign/core/ProgressBar'
import { Spinner } from '@astryxdesign/core/Spinner'
import { StatusDot } from '@astryxdesign/core/StatusDot'
import { Heading, Text } from '@astryxdesign/core/Text'
import { TextInput } from '@astryxdesign/core/TextInput'
import { focusParts } from '../../src/focus'
import { readingWords, type ReadingWords } from '../../src/words'
import type { components } from './setup.generated'

type Snapshot = components['schemas']['SharedSnapshot']
type Command = components['schemas']['SharedCommand']
type Actor = Snapshot['writer']
type Sample = {state: Snapshot; observed: number; serverTime: number}
type Section = components['schemas']['SharedText']
type Observation = {run: string; index: number; end?: number; interrupted: boolean}
const pollPeriod = 850
const heartbeatPeriod = 6000

function timeout() { return AbortSignal.timeout(4000) }
export function sharedWpm(wpm: number) { return Math.min(2400, Math.max(60, Math.round(wpm))) }

function request(body: unknown, signal: AbortSignal): RequestInit {
  return {method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify(body), signal}
}

function route(endpoint: string, name: string) { return new URL(endpoint + name) }

async function validText(section: Section): Promise<boolean> {
  const hash = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(section.text))
  return Array.from(new Uint8Array(hash), value => value.toString(16).padStart(2, '0')).join('') === section.sha256
}

export function sharedWord(words: ReadingWords, offset: number, elapsed: number, wpm: number) {
  let low = 0
  let high = words.tokens.length
  while (low < high) {
    const middle = (low + high) >>> 1
    if (words.tokens[middle].end <= offset) low = middle + 1
    else high = middle
  }
  const index = low + Math.floor(Math.max(0, elapsed) * wpm / 60_000)
  return {index, token: words.tokens[Math.min(words.tokens.length - 1, index)], complete: index >= words.tokens.length}
}

export function useSharedPlayback(endpoint: string, actor: Actor, enabled = true, watching = true) {
  const [sample, setSample] = useState<Sample>()
  const [section, setSection] = useState<Section>()
  const [tick, setTick] = useState(() => performance.now())
  const [message, setMessage] = useState('')
  const [checkpointConflict, setCheckpointConflict] = useState(false)
  const [connectionStatus, setConnectionStatus] = useState('')
  const [busy, setBusy] = useState(false)
  const latest = useRef<Sample | undefined>(undefined)
  const version = useRef(0)
  const running = useRef(false)
  const alive = useRef(false)
  const finishAttempt = useRef('')
  const observation = useRef<Observation | undefined>(undefined)
  const snapshot = sample?.state
  const matchingText = snapshot && section?.sessionId === snapshot.sessionId && section.href === snapshot.href ? section.text : ''
  const tokens = useMemo(() => readingWords(matchingText), [matchingText])
  const sectionId = snapshot?.sessionId
  const href = snapshot?.href

  function receive(state: Snapshot | undefined, began: number) {
    if (state && latest.current?.state.sessionId === state.sessionId &&
      latest.current.state.revision > state.revision) return
    const observed = performance.now()
    const next = state ? {state, observed, serverTime: state.serverTime + (observed - began) / 2} : undefined
    latest.current = next
    setSample(next)
    setTick(observed)
    if (!state) {
      setSection(undefined)
      setCheckpointConflict(false)
    }
  }

  useEffect(() => {
    alive.current = enabled
    receive(undefined, 0)
    if (!enabled) return
    const abort = new AbortController()
    let timer: number
    const poll = async () => {
      const expected = version.current
      const began = performance.now()
      try {
        const response = await fetch(endpoint, {signal: AbortSignal.any([timeout(), abort.signal])})
        const state = response.status === 200 ? await response.json() as Snapshot : undefined
        if (!abort.signal.aborted && expected === version.current) {
          if (!response.ok && latest.current) setConnectionStatus('Shared reading is unavailable. Reconnecting…')
          else if (response.ok) setConnectionStatus('')
          receive(state, began)
        }
      } catch {
        if (!abort.signal.aborted && expected === version.current) {
          if (latest.current) setConnectionStatus('Connection interrupted. Reconnecting…')
          receive(undefined, began)
        }
      } finally {
        if (!abort.signal.aborted) timer = window.setTimeout(() => void poll(), latest.current ? pollPeriod : 1800)
      }
    }
    void poll()
    return () => { alive.current = false; abort.abort(); window.clearTimeout(timer) }
  }, [endpoint, enabled])

  useEffect(() => {
    if (!sectionId || !href) return
    const abort = new AbortController()
    let timer: number
    const url = route(endpoint, '/text')
    url.searchParams.set('href', href)
    const read = async () => {
      try {
        const result = await fetch(url, {signal: AbortSignal.any([timeout(), abort.signal])})
        if (!result.ok) throw new Error()
        const body = await result.json() as Section
        if (body.sessionId !== sectionId || body.href !== href || !await validText(body)) throw new Error()
        if (!abort.signal.aborted) { setSection(body); setMessage('') }
      } catch {
        if (!abort.signal.aborted) {
          setSection(undefined)
          setMessage('Could not load the current section. Retrying…')
          timer = window.setTimeout(() => void read(), 1800)
        }
      }
    }
    void read()
    return () => { abort.abort(); window.clearTimeout(timer) }
  }, [endpoint, sectionId, href])

  useEffect(() => {
    if (!watching || !snapshot?.playing) return
    const timer = window.setInterval(() => setTick(performance.now()), Math.min(33, 15_000 / snapshot.wpm))
    return () => window.clearInterval(timer)
  }, [watching, snapshot?.playing, snapshot?.wpm])

  function position(at: number) {
    if (!sample) return undefined
    const {state, observed, serverTime} = sample
    const estimated = serverTime + Math.max(0, at - observed)
    const elapsed = state.playing ? Math.min(state.leaseUntil, estimated) - state.startedAt : 0
    return sharedWord(tokens, state.offset, elapsed, state.wpm)
  }
  const current = position(tick)
  const leaseValid = sample && sample.serverTime + Math.max(0, tick - sample.observed) < sample.state.leaseUntil
  const writer = Boolean(leaseValid && snapshot?.writer === actor)
  const observedRun = snapshot?.playing && writer && watching
    ? `${snapshot.sessionId}/${snapshot.epoch}/${snapshot.href}/${snapshot.startedAt}` : ''

  useEffect(() => {
    if (!observedRun || !current?.token || !snapshot) return
    let item = observation.current
    if (item?.run !== observedRun) {
      item = {run: observedRun, index: current.index,
        interrupted: document.hidden || current.token.start !== snapshot.offset || current.complete}
      observation.current = item
      return
    }
    if (document.hidden || current.index > item.index + 1) item.interrupted = true
    if (item.interrupted || current.index <= item.index) return
    item.index = current.index
    item.end = current.complete ? matchingText.length : current.token.start
  }, [observedRun, current?.index, current?.token, current?.complete, matchingText, snapshot])

  useEffect(() => {
    const interrupt = () => {
      if (document.hidden && observation.current) observation.current.interrupted = true
    }
    document.addEventListener('visibilitychange', interrupt)
    return () => document.removeEventListener('visibilitychange', interrupt)
  }, [])

  async function mutate(url: string, input?: unknown, isCommand = false) {
    if (running.current) return false
    running.current = true
    setBusy(true)
    setMessage('')
    const began = performance.now()
    const send = () => fetch(url, input ? request(input, timeout()) : {method: 'DELETE', signal: timeout()})
    try {
      const result = await send().catch(error => {
        if (!isCommand || !alive.current) throw error
        return send()
      })
      if (!alive.current) return false
      if (!result.ok) {
        const error = await result.json().catch(() => ({})) as {code?: string}
        if (error.code === 'shared_checkpoint_conflict') {
          setCheckpointConflict(true)
          setMessage('Your bookmark changed elsewhere. Close the TV session and reopen the saved position.')
        } else if (error.code === 'shared_writer_busy') setMessage('Pause playback or hand off to web before changing the TV session.')
        else if (error.code === 'reading_writer_busy') setMessage('Pause the other reader before playing here.')
        else if (result.status === 409) setMessage('Control or position changed. Try again when the screen updates.')
        else setMessage('Could not update shared reading. Check the connection and try again.')
        return false
      }
      if (result.status === 204) { version.current++; receive(undefined, began) }
      else {
        const body = await result.json() as Snapshot | components['schemas']['SharedReply']
        if (!alive.current) return false
        version.current++
        receive('snapshot' in body ? body.snapshot : body, began)
      }
      setCheckpointConflict(false)
      return true
    } catch {
      if (alive.current) setMessage('Could not reach WordPerch. Try again.')
      return false
    } finally {
      running.current = false
      if (alive.current) setBusy(false)
    }
  }

  function command(action: Command['action'], speed?: number) {
    if (!snapshot) return
    const useCursor = ['heartbeat', 'pause', 'offer', 'finish', 'speed'].includes(action)
    const input: Command = {epoch: snapshot.epoch, revision: snapshot.revision, operationId: crypto.randomUUID(), action}
    if (useCursor) input.offset = current?.token?.start ?? snapshot.offset
    if (useCursor && observedRun && observation.current?.run === observedRun && !document.hidden)
      input.observedEnd = observation.current.end
    if (speed !== undefined) input.wpm = speed
    return mutate(route(endpoint, '/commands').href, input, true)
  }
  const latestCommand = useRef(command)
  latestCommand.current = command

  useEffect(() => {
    if (!watching || !writer || !sectionId) return
    const timer = window.setInterval(() => {
      if (!document.hidden && !checkpointConflict) void latestCommand.current('heartbeat')
    }, heartbeatPeriod)
    return () => window.clearInterval(timer)
  }, [watching, writer, sectionId, snapshot?.epoch, checkpointConflict])

  useEffect(() => {
    if (!watching || !current?.complete || !snapshot?.playing || !writer || busy || checkpointConflict) return
    const attempt = `${snapshot.epoch}/${snapshot.revision}`
    if (finishAttempt.current === attempt) return
    finishAttempt.current = attempt
    void command('finish')
  }, [watching, current?.complete, snapshot?.playing, writer, snapshot?.revision, busy, checkpointConflict])

  const progress = matchingText && current?.token
    ? Math.min(100, Math.round((current.token.end / Math.max(1, matchingText.length)) * 100))
    : 0
  return {snapshot, current, progress, writer, leaseValid, message: message || connectionStatus, busy, command, checkpointConflict,
    start: (input: components['schemas']['SharedStart']) => mutate(endpoint, input),
    stop: () => mutate(endpoint)}
}

type Playback = ReturnType<typeof useSharedPlayback>

export function SharedPlaybackPanel({playback, actor, onClose}: {playback: Playback; actor: Actor; onClose?: () => void}) {
  const {snapshot, current, progress, writer, leaseValid, command, busy, message} = playback
  const [speed, setSpeed] = useState(String(snapshot?.wpm ?? ''))
  const action = useRef<HTMLButtonElement>(null)
  const canPlay = Boolean(current?.token && writer && !snapshot?.pending && !playback.checkpointConflict)
  const takeControl = snapshot?.pending === actor || actor === 'web' && !leaseValid
  useEffect(() => { setSpeed(String(snapshot?.wpm ?? '')) }, [snapshot?.wpm])
  useEffect(() => { if (actor === 'tv') action.current?.focus() }, [actor, takeControl, canPlay, snapshot?.playing])
  if (!snapshot) return null
  const [before, focus, after] = focusParts(current?.token?.text ?? '')
  const statusLine = `${snapshot.wpm} WPM · ${snapshot.writer === 'web' ? 'Web has control' : 'TV has control'}`
  const wordStage = current?.token
    ? <VStack gap={4} paddingBlock={actor === 'tv' ? 4 : 3}>
        <Divider variant="subtle" />
        <Text as="p" type="display-2" display="block" justify="center" data-shared-word data-offset={current.token.start}>
          {before}<Text as="span" type="inherit" color="accent"><strong>{focus}</strong></Text>{after}
        </Text>
        <Divider variant="subtle" />
      </VStack>
    : <HStack gap={3} hAlign="center" vAlign="center" paddingBlock={6}>
        <Spinner size="md" />
        <Text role="status" type="large" color="secondary">Loading reading text…</Text>
      </HStack>

  const controls = <HStack gap={3} hAlign={actor === 'tv' ? 'center' : 'start'} wrap="wrap">
    {takeControl && <Button ref={action} variant="primary" label={actor === 'tv' ? 'Take control on TV' : 'Take control on web'}
      isDisabled={busy || !current?.token} onClick={() => void command(leaseValid ? 'accept' : 'reclaim')} />}
    {canPlay && <>
      <Button ref={action} variant="primary" label={snapshot.playing ? 'Pause shared reading' : 'Play shared reading'} isDisabled={busy}
        onClick={() => void command(snapshot.playing ? 'pause' : 'play')} />
      <Button label={actor === 'web' ? 'Hand off to TV' : 'Hand off to web'} variant="secondary" isDisabled={busy}
        onClick={() => void command('offer')} />
      {snapshot.hasNext && !snapshot.playing && <Button label="Next shared section" variant="secondary" isDisabled={busy}
        onClick={() => void command('next')} />}
    </>}
    {writer && snapshot.pending && <Button label="Cancel handoff" variant="secondary" isDisabled={busy}
      onClick={() => void command('cancel_offer')} />}
    {onClose && (writer || !snapshot.playing || playback.checkpointConflict) &&
      <Button label="Close shared reading" variant="ghost" isDisabled={busy} onClick={onClose} />}
  </HStack>

  if (actor === 'tv') {
    return <VStack gap={4} minHeight="62vh" vAlign="between">
      <VStack gap={3}>
        <HStack hAlign="between" vAlign="end" wrap="wrap" gap={4}>
          <VStack gap={0.5}>
            <Text type="label" color="accent">Shared cinema reading</Text>
            <Heading level={2} type="display-1">{snapshot.title}</Heading>
          </VStack>
          <HStack gap={2} vAlign="center">
            <StatusDot variant={snapshot.playing ? 'success' : 'accent'} isPulsing={snapshot.playing}
              label={snapshot.playing ? 'Playing' : 'Paused'} />
            <Text type="large" color="secondary">{statusLine}</Text>
          </HStack>
        </HStack>
        {current?.token && <ProgressBar label="Section progress" isLabelHidden variant="accent" value={progress} max={100} />}
      </VStack>
      {wordStage}
      <VStack gap={3} hAlign="center">
        {message && <Text role="status" color="secondary">{message}</Text>}
        {writer && snapshot.pending && <Text role="status" color="accent">Paused at this word. Waiting for the other screen to take control.</Text>}
        {controls}
        {canPlay && !snapshot.playing && <HStack gap={2} hAlign="center">
          <Button label="Slower" variant="ghost" isDisabled={busy || snapshot.wpm <= 60} onClick={() => void command('speed', sharedWpm(snapshot.wpm - 25))} />
          <Button label="Faster" variant="ghost" isDisabled={busy || snapshot.wpm >= 2400} onClick={() => void command('speed', sharedWpm(snapshot.wpm + 25))} />
        </HStack>}
      </VStack>
    </VStack>
  }

  return <Card variant="default" elevation="high" padding={5}><VStack gap={4}>
    <HStack hAlign="between" vAlign="center" wrap="wrap" gap={2}>
      <VStack gap={0.5}>
        <Text type="label" color="accent">Synced with TV</Text>
        <Heading level={2}>{actor === 'web' ? 'Read together on TV' : snapshot.title}</Heading>
      </VStack>
      <HStack gap={2} vAlign="center">
        <StatusDot variant={snapshot.playing ? 'success' : 'accent'} isPulsing={snapshot.playing}
          label={snapshot.playing ? 'Playing' : 'Paused'} />
        <Text color="secondary">{statusLine}</Text>
      </HStack>
    </HStack>
    {current?.token && <ProgressBar label="Section progress" isLabelHidden variant="accent" value={progress} max={100} />}
    {wordStage}
    {message && <Text role="status" color="secondary">{message}</Text>}
    {controls}
    {writer && snapshot.pending && <Text role="status" color="accent">Paused at this word. Waiting for the other screen to take control.</Text>}
    {canPlay && !snapshot.playing && <form onSubmit={event => {
      event.preventDefault()
      if (speed.trim() && Number.isFinite(Number(speed))) void command('speed', sharedWpm(Number(speed)))
    }}><HStack gap={2} vAlign="end" wrap="wrap">
      <TextInput label="Shared words per minute" inputMode="numeric" value={speed} onChange={setSpeed} />
      <Button label="Set shared speed" variant="secondary" type="submit" isDisabled={busy} />
    </HStack></form>}
  </VStack></Card>
}
