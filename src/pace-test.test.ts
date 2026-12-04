import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import type { HeadsetFrame } from './app'
import { focusParts } from './focus'
import { createPaceTest, paceWord, PACE_WORDS } from './pace-test'

beforeEach(() => {
  vi.stubGlobal('window', globalThis)
  vi.useFakeTimers({toFake: ['performance', 'setTimeout', 'clearTimeout']})
})
afterEach(() => { vi.useRealTimers(); vi.unstubAllGlobals() })

it('sends all numbered words in order at the selected size and measures intervals between acceptances', async () => {
  const show = vi.fn(async (_frame: HeadsetFrame) => {})
  const save = vi.fn()
  const test = createPaceTest(show, save)
  await test.open(40)
  await test.ready(56)
  await test.tap()
  await vi.advanceTimersByTimeAsync(61_000)
  const frames = show.mock.calls.map(([frame]) => frame).filter(frame => /·\d{3}$/.test(frame.word))
  expect(frames).toHaveLength(PACE_WORDS)
  frames.forEach((frame, i) => {
    expect(frame.word).toBe(paceWord(i))
    expect(frame.wordSize).toBe(56)
    expect(frame.status).toBe('')
    expect(focusParts(frame.word)[1]).toMatch(/^[a-z]$/)
  })
  const report = save.mock.lastCall![0]
  expect(report).toMatchObject({outcome: 'Complete', size: 56, count: 505})
  expect(report.rate).toBeCloseTo(505, 0)
  expect(report.p95GapMs).toBeLessThanOrEqual(120)
  expect(test.phase()).toBe('result')
})

it('keeps a rejected word out of the result and lets a fresh run start', async () => {
  const show = vi.fn(async (frame: HeadsetFrame) => {
    if (frame.word === paceWord(8)) throw new Error('sendFailed')
  })
  const save = vi.fn()
  const test = createPaceTest(show, save)
  await test.open(30)
  await test.tap()
  await vi.advanceTimersByTimeAsync(3_000)
  expect(save).toHaveBeenCalledTimes(1)
  expect(save.mock.lastCall![0]).toMatchObject({outcome: 'Display error', count: 8})
  await test.open(48)
  await test.tap()
  await vi.advanceTimersByTimeAsync(300)
  await test.tap()
  await vi.advanceTimersByTimeAsync(3_000)
  expect(save.mock.lastCall![0]).toMatchObject({outcome: 'Stopped', count: 2, size: 48})
  expect(save).toHaveBeenCalledTimes(2)
})

it('invalidates an in-flight frame when the glasses disconnect', async () => {
  let acknowledge!: () => void
  const show = vi.fn(async (frame: HeadsetFrame) => {
    if (frame.word === paceWord(0)) await new Promise<void>(resolve => { acknowledge = resolve })
  })
  const save = vi.fn()
  const test = createPaceTest(show, save)
  await test.open(40)
  await test.tap()
  await vi.advanceTimersByTimeAsync(200)
  test.close('Disconnected')
  acknowledge()
  await vi.advanceTimersByTimeAsync(2000)
  expect(test.phase()).toBe('closed')
  expect(save).toHaveBeenCalledTimes(1)
  expect(save.mock.lastCall![0]).toMatchObject({outcome: 'Disconnected', count: 0, rate: null})
  expect(show.mock.lastCall![0].word).toBe(paceWord(0))
})
