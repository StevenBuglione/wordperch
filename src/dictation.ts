import { AudioInputSource, type AudioEvent, type EvenAppBridge } from '@evenrealities/even_hub_sdk'
import type { FlowReadApp } from './app'
import { pcmHasSpeech } from './assistant-mic'

// The bridge delivers 16 kHz mono signed PCM. Commit about one second at a time.
const SECOND = 32000
export function createDictation(bridge: EvenAppBridge, app: FlowReadApp, idle = () => {}) {
  let capture: {bytes: Uint8Array<ArrayBuffer>[]; length: number; total: number; writes: Promise<void>; ending: boolean;
    handsFree:boolean; quiet:number; heard:boolean} | undefined
  const flush = (current: NonNullable<typeof capture>) => {
    if (!current.length) return
    const pcm = new Uint8Array(current.length)
    let at = 0
    for (const part of current.bytes) { pcm.set(part, at); at += part.length }
    current.bytes = []
    current.length = 0
    current.writes = current.writes.then(() => app.appendDictation(pcm))
    void current.writes.catch(() => {})
  }
  async function finish() {
    const current = capture
    if (!current || current.ending) return
    current.ending = true
    try {
      await bridge.audioControl(false)
    } finally {
      flush(current)
      try { await current.writes; await app.finishDictation(current.total > 0) }
      catch { await app.dictationIssue('Recording interrupted. Check your notebook for saved audio.') }
      finally { capture = undefined; idle() }
    }
  }
  return {
    active: () => Boolean(capture),
    async start(handsFree = false) {
      if (capture) return
      try {
        await app.prepareDictation()
        capture = {bytes: [], length: 0, total: 0, writes: Promise.resolve(), ending: false,handsFree,quiet:0,heard:false}
        if (!(await bridge.audioControl(true, AudioInputSource.Glasses))) throw new Error('Allow microphone access in Even Realities.')
        await app.dictationListening(handsFree)
      } catch (error) {
        if (capture) await finish().catch(() => {})
        else idle()
        await app.dictationIssue(error instanceof Error ? error.message : 'Could not open microphone')
      }
    },
    receive(event: AudioEvent) {
      const current = capture
      if (!current || current.ending || event.source !== AudioInputSource.Glasses) return
      const bytes = event.audioPcm.slice(0, 120 * SECOND - current.total)
      if (current.handsFree) {
        if (pcmHasSpeech(bytes)) {current.heard = true; current.quiet = 0}
        else current.quiet += bytes.length
        if (!current.heard) {
          if (current.quiet >= 8 * SECOND) void finish().catch(() => {})
          return
        }
      }
      current.bytes.push(bytes)
      current.length += bytes.length
      current.total += bytes.length
      if (current.length >= SECOND) flush(current)
      if (current.total >= 120 * SECOND || (current.handsFree && current.quiet >= 2.2 * SECOND)) void finish().catch(() => {})
    },
    finish,
  }
}
