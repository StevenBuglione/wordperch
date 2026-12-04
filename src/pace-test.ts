import { startCadence } from './cadence'
import type { HeadsetFrame } from './app'
import { glassesPlaybackSize, type WordSize } from './word-image'

export const PACE_WPM = 505
export const PACE_WORDS = 505
const dwell = 60_000 / PACE_WPM
const sample = 'river amber leaf stone tide cloud fern trail sky oak dawn rain'.split(' ')
export function paceWord(index: number) {
  return sample[index % sample.length] + '·' + String(index + 1).padStart(3, '0')
}

type Outcome = 'Complete' | 'Stopped' | 'Disconnected' | 'Display error'
type Phase = 'closed' | 'ready' | 'running' | 'result'
export type PaceReport = {
  outcome: Outcome; size?: WordSize; count: number; rate: number | null
  elapsedMs: number; p95GapMs: number | null; maxGapMs: number | null; p95SendMs: number | null
}

function p95(values: number[]) {
  if (!values.length) return null
  return Math.round([...values].sort((a, b) => a - b)[Math.ceil(values.length * .95) - 1])
}

export function paceReportLines(report: PaceReport) {
  const {outcome, size, count, rate, p95GapMs, maxGapMs} = report
  const lines = [outcome + ' · ' + (size === undefined ? 'Fast mode' : size + ' px'), count + '/' + PACE_WORDS + ' accepted']
  if (rate !== null) lines.push(rate.toFixed(1) + ' WPM accepted')
  if (p95GapMs !== null) lines.push('Gap P95 ' + p95GapMs + ' · Max ' + maxGapMs + ' ms')
  return lines
}

export function createPaceTest(show: (frame: HeadsetFrame) => Promise<void>, save: (report: PaceReport) => void) {
  let phase: Phase = 'closed'
  let generation = 0
  let size: WordSize | undefined
  let accepted: number[] = []
  let sends: number[] = []
  let cancel: (() => void) | undefined
  let finishTimer: number | undefined

  function finish(outcome: Outcome) {
    cancel?.()
    window.clearTimeout(finishTimer)
    generation++
    const gaps = accepted.slice(1).map((time, i) => time - accepted[i])
    const elapsedMs = gaps.length ? accepted[accepted.length - 1] - accepted[0] : 0
    const report = {outcome, size, count: accepted.length, elapsedMs,
      rate: elapsedMs > 0 ? gaps.length * 60_000 / elapsedMs : null,
      p95GapMs: p95(gaps), maxGapMs: gaps.length ? Math.round(Math.max(...gaps)) : null,
      p95SendMs: p95(sends)}
    phase = 'result'
    save(report)
    return report
  }

  async function result(outcome: Outcome) {
    const report = finish(outcome)
    await show({word: '505 WPM test', lines: paceReportLines(report), status: 'Tap to return'}).catch(() => {})
  }

  async function ready(selected: WordSize) {
    size = glassesPlaybackSize(PACE_WPM, selected)
    phase = 'ready'
    try {
      await show({word: 'Ready', wordSize: size, titles: '505 WPM test',
        status: 'Fast mode · Built-in font\nLock iPhone · Tap ring to start'})
    } catch { await result('Display error') }
  }

  async function start() {
    phase = 'running'
    const run = ++generation
    try {
      // Clear the instruction text before timing numbered frames.
      await show({word: 'Start', wordSize: size, status: '', nextWord: paceWord(0)})
      if (generation !== run) return
      cancel = startCadence(dwell, async () => {
        const index = accepted.length
        const started = performance.now()
        try {
          await show({word: paceWord(index), wordSize: size, status: '',
            nextWord: index + 1 < PACE_WORDS ? paceWord(index + 1) : undefined})
        } catch {
          if (generation === run) await result('Display error')
          return false
        }
        if (generation !== run) return false
        const now = performance.now()
        accepted.push(now)
        sends.push(now - started)
        if (accepted.length < PACE_WORDS) return true
        finishTimer = window.setTimeout(() => { if (generation === run) void result('Complete') }, dwell)
        return false
      })
    } catch { if (generation === run) await result('Display error') }
  }

  function close(reason: Outcome = 'Stopped') {
    if (phase === 'running') finish(reason)
    generation++
    phase = 'closed'
  }

  return {
    phase: () => phase,
    async open(selected: WordSize) { close(); accepted = []; sends = []; await ready(selected) },
    async tap() {
      if (phase === 'ready') await start()
      else if (phase === 'running') await result('Stopped')
      else close()
    },
    close,
  }
}
