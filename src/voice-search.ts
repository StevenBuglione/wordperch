import { AudioInputSource, type AudioEvent, type EvenAppBridge } from '@evenrealities/even_hub_sdk'
import type { FlowReadApp } from './app'

const CLIP_MS = 5_000
const CLIP_BYTES = 16_000 * 2 * 5
const MIN_CLIP_BYTES = 8_000

type Capture = {
  phase: 'opening' | 'recording' | 'searching'
  audio: Uint8Array<ArrayBuffer>
  length: number
  abort: AbortController
  timer?: number
}

export function createVoiceSearch(bridge: EvenAppBridge, app: FlowReadApp, idle = () => {}) {
  let capture: Capture | undefined

  async function finish() {
    const clip = capture
    if (!clip || clip.phase !== 'recording') return
    clip.phase = 'searching'
    window.clearTimeout(clip.timer)
    try {
      if (!(await bridge.audioControl(false)) && !(await bridge.audioControl(false))) {
        throw new Error('The glasses microphone could not close. Leave Wordperch and reopen it.')
      }
      if (clip.abort.signal.aborted) return
      if (clip.length < MIN_CLIP_BYTES) throw new Error('Say a title or author, then tap to search.')
      await app.finishVoiceSearch(clip.audio.buffer.slice(0, clip.length - clip.length % 2), clip.abort.signal)
    } catch (error) {
      if (!clip.abort.signal.aborted) await app.voiceError(error instanceof Error ? error.message : 'Try again.')
    } finally {
      clip.audio.fill(0)
      if (capture === clip) { capture = undefined; idle() }
    }
  }

  return {
    active: () => capture !== undefined,
    finish,
    async start() {
      if (capture) return
      const clip: Capture = {phase: 'opening', audio: new Uint8Array(CLIP_BYTES), length: 0, abort: new AbortController()}
      capture = clip
      try {
        await app.startVoiceSearch()
        if (clip.abort.signal.aborted) return
        const accepted = await bridge.audioControl(true, AudioInputSource.Glasses)
        if (clip.abort.signal.aborted) {
          if (accepted) await bridge.audioControl(false)
          return
        }
        if (!accepted) throw new Error('Allow microphone access in Even Realities.')
        clip.phase = 'recording'
        clip.timer = window.setTimeout(() => { void finish().catch(() => {}) }, CLIP_MS)
      } catch (error) {
        if (capture === clip) {
          capture = undefined
          await bridge.audioControl(false).catch(() => {})
          await app.voiceError(error instanceof Error ? error.message : 'The glasses microphone could not open.')
          idle()
        }
      }
    },
    receive(event: AudioEvent) {
      const clip = capture
      if (clip?.phase !== 'recording' || event.source !== AudioInputSource.Glasses) return
      const bytes = event.audioPcm.subarray(0, CLIP_BYTES - clip.length)
      clip.audio.set(bytes, clip.length)
      clip.length += bytes.length
      if (clip.length >= CLIP_BYTES) void finish().catch(() => {})
    },
    async cancel() {
      const clip = capture
      if (!clip) return
      capture = undefined
      clip.abort.abort()
      clip.audio.fill(0)
      window.clearTimeout(clip.timer)
      app.cancelVoiceSearch()
      await bridge.audioControl(false).catch(() => {})
      idle()
    },
  }
}
