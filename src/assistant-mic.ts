import { AudioInputSource, type AudioEvent, type EvenAppBridge } from '@evenrealities/even_hub_sdk'
import type { FlowReadApp } from './app'
import type { KeywordSpotter } from '@sherpaw/kws'

const sampleRate = 16_000
const second = 2 * sampleRate
const silenceBytes = Math.round(.62 * second)
const maxBytes = 14 * second
const minBytes = second / 4

function samples(pcm: Uint8Array): Float32Array<ArrayBuffer> {
  const result = new Float32Array(Math.floor(pcm.length / 2))
  const view = new DataView(pcm.buffer, pcm.byteOffset, pcm.byteLength)
  for (let i = 0; i < result.length; i++) result[i] = view.getInt16(i * 2, true) / 32768
  return result
}

export function pcmHasSpeech(pcm: Uint8Array) {
  const frames = samples(pcm)
  let energy = 0
  for (const sample of frames) energy += sample * sample
  return energy / frames.length >= 0.00013
}

export function utterance() {
  let chunks: Uint8Array[] = []
  let bytes = 0, speaking = false, silence = 0
  return {
    heard: () => speaking,
    add(chunk: Uint8Array) {
      chunk = chunk.slice(0, Math.min(chunk.length & ~1, maxBytes - bytes))
      if (!chunk.length) return bytes >= maxBytes
      const loud = pcmHasSpeech(chunk)
      chunks.push(chunk)
      bytes += chunk.length
      if (loud) { speaking = true; silence = 0 }
      else silence += chunk.length
      if (!speaking) {
        while (chunks.length > 1 && bytes - chunks[0].length > second / 3) {
          const old = chunks.shift()!
          bytes -= old.length
          old.fill(0)
        }
      }
      return bytes >= maxBytes || (speaking && bytes >= minBytes && silence >= silenceBytes)
    },
    take() {
      const result = speaking && bytes >= minBytes ? new Uint8Array(bytes) : undefined
      let offset = 0
      for (const chunk of chunks) {
        result?.set(chunk, offset)
        offset += chunk.length
        chunk.fill(0)
      }
      chunks = []
      bytes = silence = 0
      speaking = false
      return result?.buffer
    },
  }
}

export function createAssistantMic(bridge: EvenAppBridge, app: FlowReadApp) {
  type Mode = 'wake' | 'turn'
  let mode: Mode | undefined
  let online = false
  let available = true
  let pending = Promise.resolve()
  let queued = false
  let lastFrameAt = 0
  let expectingPCM = true
  let retryAt = 0
  let detector: {name:string; abort:AbortController; ready:Promise<KeywordSpotter>} | undefined
  let decoding = false
  let wakeSamples: Float32Array<ArrayBuffer> = new Float32Array()
  let recent: Uint8Array[] = []
  let wakeQuiet = 0
  let wakeHadSpeech = false
  let wakePriming = false
  let recording = utterance()

  function clearAudio() {
    const discarded = recording.take()
    if (discarded) new Uint8Array(discarded).fill(0)
    clearWakeBuffer()
  }

  function configuration() {
    const {name,wake,pronounced} = app.voicePreference()
    return wake ? pronounced || name : undefined
  }

  function desired(): Mode | undefined {
    if (!online || !available || performance.now() < retryAt) return
    if (app.readingAssistant.listening()) return 'turn'
    if (configuration() && app.canWakeAssistant()) return 'wake'
  }

  function releaseDetector() {
    detector?.abort.abort()
    detector = undefined
  }

  function loadDetector(name: string) {
    if (detector?.name === name) return detector.ready
    releaseDetector()
    const abort = new AbortController()
    const ready = import('./wake-word').then(module => module.openWakeWord(name,abort.signal))
    detector = {name,abort,ready}
    return ready
  }

  function refresh() {
    if (queued) return pending
    queued = true
    pending = pending.catch(() => {}).then(async () => {
      queued = false
      let next = desired()
      const name = configuration()
      try {
        const changed = detector && detector.name !== name
        if (changed) releaseDetector()
        if (!changed && next === mode && (!mode || performance.now() - lastFrameAt < 5000)) return
        if (mode) {
          if (performance.now() - lastFrameAt >= 5000) app.trace?.('mic.no-frames',{mode,duration:Math.round(performance.now()-lastFrameAt)})
          mode = undefined
          clearAudio()
          if (!(await bridge.audioControl(false)) && online) throw new Error('The microphone didn’t stop. Reopen Wordperch to retry.')
        }
        if (next === 'wake' && name) {
          app.showWakeStatus('Loading wake phrase')
          const spotter = await loadDetector(name)
          if (configuration() !== name || desired() !== 'wake') return
          await spotter.reset()
        }
        next = desired()
        if (!next) return
        if (!(await bridge.audioControl(true,AudioInputSource.Glasses))) throw new Error('Allow microphone access in Even Realities.')
        mode = next
        expectingPCM = true
        lastFrameAt = performance.now()
        app.trace?.('mic.armed',{mode:next})
        if (next === 'turn') app.assistantReadyTone?.()
        app.showWakeStatus(next === 'wake' ? `Say “Hey ${app.voicePreference().name}”` : '')
      } catch (error) {
        const wanted = desired()
        if (!wanted) return
        retryAt = performance.now() + 10_000
        mode = undefined
        const message = error instanceof Error ? error.message : 'The glasses microphone is unavailable.'
        app.trace?.('mic.arm-failed',{mode:wanted,code:error instanceof Error ? error.name : undefined})
        if (wanted === 'turn') app.readingAssistant.microphoneError(message)
        else app.showWakeStatus(message)
        releaseDetector()
      }
    })
    return pending
  }

  function finish(resumeIfEmpty: boolean) {
    if (mode !== 'turn') return false
    const clip = recording.take()
    if (clip) {
      app.trace?.('mic.turn-captured',{bytes:clip.byteLength,source:resumeIfEmpty ? 'ring' : 'silence'})
      void app.readingAssistant.audio(clip)
    }
    else if (resumeIfEmpty) app.readingAssistant.close(true)
    return Boolean(clip)
  }

  return {
    refresh,
    status(connected: boolean) {
      online = connected
      retryAt = 0
      if (!connected) releaseDetector()
      void refresh().catch(() => {})
    },
    async exclusive(active: boolean) {
      available = !active
      if (!active) retryAt = 0
      if (active && mode === 'wake') app.showWakeStatus('Wake phrase paused')
      // A user action can preempt a model load without waiting for it to finish.
      if (active && !mode) releaseDetector()
      await refresh()
    },
    finish,
    receive(event: AudioEvent) {
      if (!mode || !online || !available || event.source !== AudioInputSource.Glasses) return
      lastFrameAt = performance.now()
      if (expectingPCM) {
        expectingPCM = false
        app.trace?.('mic.first-frame',{mode,bytes:event.audioPcm.byteLength})
      }
      const audio = event.audioPcm
      if (mode === 'turn') {
        if (app.readingAssistant.listening()) {
          app.readingAssistant.liveAudio(audio)
          if (recording.add(audio)) finish(false)
          else if (recording.heard()) app.readingAssistant.heardSpeech()
        }
        return
      }
      if (!detector || desired() !== 'wake') return
      recent.push(audio.slice())
      while (recent.length > 1 && recent.reduce((size, chunk) => size + chunk.length, 0) > second * 1.4) recent.shift()?.fill(0)
      const numeric = samples(audio)
      let energy = 0
      for (const sample of numeric) energy += sample * sample
      if (energy / numeric.length > 0.000035) {
        if (!wakeHadSpeech) wakePriming = true
        wakeHadSpeech = true
        wakeQuiet = 0
      } else wakeQuiet += numeric.length
      if (!wakeHadSpeech) return
      const keep = wakeSamples.subarray(Math.max(0, wakeSamples.length - sampleRate))
      const joined = new Float32Array(keep.length + numeric.length)
      joined.set(keep)
      joined.set(numeric,keep.length)
      wakeSamples = joined
      if (decoding) return
      decoding = true
      const spotter = detector
      const input = wakeSamples
      wakeSamples = new Float32Array()
      const prime = wakePriming
      wakePriming = false
      void spotter.ready.then(async engine => {
        if (prime) {
          await engine.reset()
          await engine.processAudio(new Float32Array(sampleRate / 10),sampleRate)
        }
        const hits = await engine.processAudio(input,sampleRate)
        if (mode !== 'wake' || !available || spotter !== detector || desired() !== 'wake') return
        if (!hits.length) {
          if (wakeHadSpeech && wakeQuiet >= sampleRate) {
            wakeHadSpeech = false
            wakeQuiet = 0
          }
          return
        }
        app.trace?.('mic.wake-detected')
        if (app.openReadingAssistant(true,false,true)) {
          // Keep the mic open across activation so the first words can arrive with the wake phrase.
          mode = 'turn'
          app.assistantReadyTone?.()
          recording = utterance()
          for (const part of recent) {
            app.readingAssistant.liveAudio(part)
            recording.add(part)
          }
          clearWakeBuffer()
        }
      }).catch(() => {
        if (spotter === detector) {
          app.trace?.('mic.wake-failed')
          releaseDetector()
          lastFrameAt = -Infinity
          void refresh().catch(() => {})
        }
      }).finally(() => { input.fill(0); decoding = false })
    },
  }

  function clearWakeBuffer() {
    wakeSamples.fill(0)
    wakeSamples = new Float32Array()
    for (const part of recent) part.fill(0)
    recent = []
    wakeQuiet = 0
    wakeHadSpeech = false
    wakePriming = false
  }
}
