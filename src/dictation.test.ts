import { describe, expect, it, vi } from 'vitest'
import { AudioInputSource, type EvenAppBridge, type AudioEvent } from '@evenrealities/even_hub_sdk'
import type { FlowReadApp } from './app'
import { createDictation } from './dictation'

describe('G2 note dictation', () => {
  it('keeps more than five seconds and waits for ordered local writes before confirming', async () => {
    const captures: number[] = []
    const events: string[] = []
    let release!: () => void
    const firstWrite = new Promise<void>(resolve => {release=resolve})
    const app = {prepareDictation: vi.fn(),dictationListening:vi.fn(),dictationIssue:vi.fn(),
      async appendDictation(pcm:Uint8Array) {await firstWrite; captures.push(pcm[0])},
      async finishDictation(ok:boolean) {events.push(ok?'saved':'empty')},
    } as unknown as FlowReadApp
    const bridge = {audioControl:vi.fn(async () => true)} as unknown as EvenAppBridge
    const rec = createDictation(bridge,app)
    await rec.start()
    for(let i=0;i<8;i++)rec.receive({source:AudioInputSource.Glasses,audioPcm:new Uint8Array(32000).fill(i)} as AudioEvent)
    const saved=rec.finish()
    await Promise.resolve()
    expect(events).toEqual([])
    release()
    await saved
    expect(captures).toEqual([0,1,2,3,4,5,6,7])
    expect(events).toEqual(['saved'])
    expect(bridge.audioControl).toHaveBeenLastCalledWith(false)
  })

  it('automatically saves a voice-started note after speech and a pause', async () => {
    const app = {prepareDictation:vi.fn(),dictationListening:vi.fn(),dictationIssue:vi.fn(),
      appendDictation:vi.fn().mockResolvedValue(undefined),finishDictation:vi.fn().mockResolvedValue(undefined)} as unknown as FlowReadApp
    const bridge = {audioControl:vi.fn(async () => true)} as unknown as EvenAppBridge
    const restored = vi.fn()
    const rec = createDictation(bridge,app,restored)
    await rec.start(true)
    const send = (audioPcm: Uint8Array<ArrayBuffer>) => rec.receive({source:AudioInputSource.Glasses,audioPcm} as AudioEvent)
    send(new Uint8Array(32000))
    expect(app.appendDictation).not.toHaveBeenCalled()
    send(new Uint8Array(32000).fill(35))
    send(new Uint8Array(32000))
    send(new Uint8Array(32000))
    send(new Uint8Array(8000))
    await vi.waitFor(() => expect(app.finishDictation).toHaveBeenCalledWith(true))
    expect(restored).toHaveBeenCalledOnce()
    expect(rec.active()).toBe(false)
  })
})
