import { AudioEvent, AudioInputSource, type EvenAppBridge } from '@evenrealities/even_hub_sdk'
import { afterEach, describe, expect, it, vi } from 'vitest'
import type { FlowReadApp } from './app'
import { matchSpokenBooks, shelfItems } from './shelf'
import { createVoiceSearch } from './voice-search'

afterEach(() => vi.unstubAllGlobals())

describe('glasses voice search', () => {
  it('opens the glasses microphone on demand and closes it before sending audio', async () => {
    vi.stubGlobal('window', globalThis)
    const audioControl = vi.fn(async () => true)
    const startVoiceSearch = vi.fn(async () => {})
    const finishVoiceSearch = vi.fn(async (audio: ArrayBuffer) => {
      expect(audio.byteLength).toBe(8_000)
      expect(audioControl).toHaveBeenLastCalledWith(false)
    })
    const bridge = {audioControl} as unknown as EvenAppBridge
    const app = {startVoiceSearch, finishVoiceSearch} as unknown as FlowReadApp
    const voice = createVoiceSearch(bridge, app)
    const clip = new AudioEvent({source: AudioInputSource.Glasses, audioPcm: new Uint8Array(8_000)})
    voice.receive(clip)
    expect(audioControl).not.toHaveBeenCalled()
    await voice.start()
    expect(audioControl).toHaveBeenCalledWith(true, AudioInputSource.Glasses)
    voice.receive(new AudioEvent({source: AudioInputSource.Phone, audioPcm: new Uint8Array(8_000)}))
    voice.receive(clip)
    await voice.finish()
    expect(finishVoiceSearch).toHaveBeenCalledOnce()
    expect(voice.active()).toBe(false)
  })

  it('prioritizes a spoken title and also finds books by author', () => {
    const items = shelfItems([
      {id: '1', title: 'Dune', author: 'Frank Herbert', cover: false},
      {id: '2', title: 'Dune Messiah', author: 'Frank Herbert', cover: false},
      {id: '3', title: 'The Trial', author: 'Franz Kafka', cover: false},
    ], [])
    expect(matchSpokenBooks(items, 'Search for Dune.').map(item => item.entry.id)).toEqual(['1', '2'])
    expect(matchSpokenBooks(items, 'Fine dune by Frank Herbert?')[0]?.entry.id).toBe('1')
    expect(matchSpokenBooks(items, 'Frank Herbert').map(item => item.entry.id)).toEqual(['1', '2'])
    expect(matchSpokenBooks(items, 'There is no match.')).toEqual([])
  })
})
