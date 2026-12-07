import { useEffect, useMemo, useRef, useState } from 'react'
import { Button } from '@astryxdesign/core/Button'
import { HStack, VStack } from '@astryxdesign/core/Layout'
import { Heading, Text } from '@astryxdesign/core/Text'
import { TextInput } from '@astryxdesign/core/TextInput'
import { focusParts } from '../../src/focus'
import { createReader, DEFAULT_WPM, clampWpm, type ReaderState } from '../../src/reader'
import { readingWords } from '../../src/words'
import type { ReadingTracker } from './reading-evidence'

export function SpeedReader({ text, offset, initialWpm, onSpeed, onDone, onPause, saving, status, startEvidence }: {
  text: string
  offset: number
  initialWpm: number
  onSpeed: (wpm: number) => void
  onDone: (offset: number) => void
  onPause: (offset: number) => void
  saving: boolean
  status: string
  startEvidence?: (offset: number) => ReadingTracker
}) {
  const words = useMemo(() => readingWords(text), [text])
  const model = useMemo(() => {
    const index = words.tokens.findIndex(token => token.end > offset)
    return createReader(words, {wpm: initialWpm, resume: {index: index >= 0 ? index : words.tokens.length - 1, paused: true}})
  }, [words, offset, initialWpm])
  const [state, setState] = useState(() => model.getState())
  const [wpm, setWpm] = useState(String(initialWpm))
  const [finishing, setFinishing] = useState(false)
  const next = useRef<number | undefined>(undefined)
  const tracker = useRef<ReadingTracker>(undefined)
  const closing = useRef(Promise.resolve())

  function finishEvidence() {
    if (tracker.current) {
      closing.current = tracker.current.close()
      tracker.current = undefined
    }
    return closing.current
  }

  useEffect(() => () => { void finishEvidence() }, [])

  function update(value: ReaderState) {
    window.clearTimeout(next.current)
    setState(value)
  }

  useEffect(() => {
    if (state.paused || state.complete) return
    next.current = window.setTimeout(() => {
      if (document.hidden) return
      const token = words.tokens[state.index]
      if (token) {
        const end = words.tokens[state.index + 1]?.start ?? text.length
        tracker.current?.observed(Math.max(end, token.end))
      }
      const value = model.tick()
      setState(value)
      if (value.complete) void finishEvidence()
    }, state.dwellMs)
    function pauseOnHide() {
      if (document.hidden) {
        window.clearTimeout(next.current)
        setState(model.actions.pause())
        void finishEvidence()
      }
    }
    document.addEventListener('visibilitychange', pauseOnHide)
    return () => {
      window.clearTimeout(next.current)
      document.removeEventListener('visibilitychange', pauseOnHide)
    }
  }, [model, state, text, words])

  const token = words.tokens[state.index]
  const [before, focus, after] = focusParts(token?.text ?? '')
  function backToPage() {
    window.clearTimeout(next.current)
    void finishEvidence().then(() => onDone(token?.start ?? offset))
  }

  return <VStack gap={4}>
    <Heading level={2}>Speed reader</Heading>
    <Text as="p" type="display-2" display="block" justify="center" data-speed-word>{before}<strong>{focus}</strong>{after}</Text>
    {state.complete && <Text role="status">End of section.</Text>}
    {status && <Text role="status">{status}</Text>}
    <HStack gap={2} wrap="wrap">
      {state.paused || state.complete
        ? <Button label="Play" isDisabled={saving || finishing || state.complete || !token} onClick={() => {
          if (token) tracker.current = startEvidence?.(token.start)
          update(model.actions.resume())
        }} />
        : <Button label="Pause" onClick={() => {
          const paused = model.actions.pause()
          update(paused)
          setFinishing(true)
          void finishEvidence().then(() => {
            onPause(words.tokens[paused.index]?.start ?? offset)
            setFinishing(false)
          })
        }} />}
      <Button label="Back to page" variant="secondary" isDisabled={saving || finishing} onClick={backToPage} />
    </HStack>
    {state.paused && <form onSubmit={event => {
      event.preventDefault()
      const limit = clampWpm(wpm.trim() ? Number(wpm) : DEFAULT_WPM)
      setWpm(String(limit))
      update(model.actions.setWpm(limit))
      onSpeed(limit)
    }}><HStack gap={2} wrap="wrap" vAlign="end">
      <TextInput label="Words per minute" inputMode="numeric" value={wpm} onChange={setWpm} />
      <Button label="Set speed" type="submit" variant="secondary" />
    </HStack></form>}
  </VStack>
}
