import { describe, expect, it } from 'vitest'
import { utterance } from './assistant-mic'

function clip(value: number) {
  const audio = new Uint8Array(3200)
  const view = new DataView(audio.buffer)
  for (let at = 0; at < audio.length; at += 2) view.setInt16(at,value,true)
  return audio
}

describe('assistant microphone endpointing', () => {
  it('ignores silence until a speaker starts and automatically ends a spoken turn', () => {
    const mic = utterance()
    for (let i=0; i<30; i++) expect(mic.add(clip(0))).toBe(false)
    expect(mic.take()).toBeUndefined()
    for (let i=0; i<6; i++) expect(mic.add(clip(4000))).toBe(false)
    expect(mic.heard()).toBe(true)
    for (let i=0; i<6; i++) expect(mic.add(clip(0))).toBe(false)
    expect(mic.add(clip(0))).toBe(true)
    expect(mic.take()?.byteLength).toBe(13 * 3200)
    expect(mic.heard()).toBe(false)
  })

  it('caps a continuous turn at fourteen seconds', () => {
    const mic = utterance()
    for (let i=0; i<139; i++) expect(mic.add(clip(4000))).toBe(false)
    expect(mic.add(clip(4000))).toBe(true)
    expect(mic.take()?.byteLength).toBe(448000)
  })
})
