import { ImageRawDataUpdateResult, OsEventTypeList, StartUpPageCreateResult, type CreateStartUpPageContainer, type EvenHubEvent, type ImageRawDataUpdate, type RebuildPageContainer, type TextContainerUpgrade } from '@evenrealities/even_hub_sdk'
import { afterEach, expect, it, vi } from 'vitest'
import type { FlowReadApp, HeadsetFrame } from './app'
import { connectGlasses } from './glasses'

const {waitForBridge} = vi.hoisted(() => ({waitForBridge: vi.fn()}))
vi.mock('@evenrealities/even_hub_sdk', async importOriginal => ({
  ...await importOriginal<typeof import('@evenrealities/even_hub_sdk')>(),
  waitForEvenAppBridge: waitForBridge,
}))
vi.mock('./word-image', async importOriginal => ({
  ...await importOriginal<typeof import('./word-image')>(),
  wordImageRenderer: (size: number) => () => Uint8Array.of(size),
}))

afterEach(() => vi.unstubAllGlobals())

const connectTestGlasses = (app: FlowReadApp) => connectGlasses(Object.assign({
  voicePreference: () => ({wake:false,pronounced:'',name:'Wordperch'}),
  readingAssistant: {active: () => false, listening: () => false},
  onVoicePreferenceChange: vi.fn(),
}, app) as FlowReadApp)


it('puts the saved word on the startup page before waiting for any further display update', async () => {
  vi.stubGlobal('window', globalThis)
  vi.stubGlobal('document', {hidden: true})
  const startup = vi.fn(async (_page: CreateStartUpPageContainer) => StartUpPageCreateResult.success)
  const rebuild = vi.fn(async () => true)
  waitForBridge.mockResolvedValue({createStartUpPageContainer: startup, rebuildPageContainer: rebuild,
    onEvenHubEvent: vi.fn(), onDeviceStatusChanged: vi.fn()})
  const app = {output: async (show: (frame: HeadsetFrame) => Promise<void>) => {
    await show({word: 'Saved', titles: 'A cached book', status: 'Paused · 270 WPM'})
  }} as unknown as FlowReadApp
  await connectTestGlasses(app)
  const text = startup.mock.lastCall?.[0].textObject?.map(item => item.content?.trim())
  expect(text).toContain('Saved')
  expect(text).toContain('A cached book')
  expect(rebuild).not.toHaveBeenCalled()
})

it('applies a duplicate ring tap once and rebuilds the glasses after a missed update', async () => {
  vi.stubGlobal('window', globalThis)
  let sendEvent: (event: EvenHubEvent) => void = () => {}
  let render: (frame: HeadsetFrame) => Promise<void> = async () => {}
  const rebuild = vi.fn(async (_page: RebuildPageContainer) => true)
  const bridge = {
    createStartUpPageContainer: vi.fn(async () => StartUpPageCreateResult.success),
    rebuildPageContainer: rebuild,
    textContainerUpgrade: vi.fn(async () => false),
    onEvenHubEvent: (handle: typeof sendEvent) => { sendEvent = handle },
    onDeviceStatusChanged: vi.fn(),
  }
  waitForBridge.mockResolvedValue(bridge)
  const action = vi.fn(async () => { await render({word: 'Second', status: ''}) })
  const app = {output: async (callback: typeof render) => { render = callback }, action, disconnect: vi.fn()} as unknown as FlowReadApp
  await connectTestGlasses(app)
  const tap = {sysEvent: {eventType: OsEventTypeList.CLICK_EVENT}} as EvenHubEvent
  sendEvent(tap)
  sendEvent(tap)
  await vi.waitFor(() => expect(rebuild).toHaveBeenCalledOnce())
  expect(action).toHaveBeenCalledExactlyOnceWith('toggle')
  const reading = rebuild.mock.calls[0][0].textObject?.find(container => container.containerName === 'word')
  expect(reading?.content?.trim()).toBe('Second')
  expect(app.disconnect).not.toHaveBeenCalled()
})

it('uses the same native word container through playback, phone lock, and pause', async () => {
  vi.stubGlobal('window', globalThis)
  const documentState = {hidden: false}
  vi.stubGlobal('document', documentState)
  let render: (frame: HeadsetFrame) => Promise<void> = async () => {}
  const rebuild = vi.fn(async (_page: RebuildPageContainer) => true)
  const startup = vi.fn(async (_page: CreateStartUpPageContainer) => StartUpPageCreateResult.success)
  const text = vi.fn(async (_update: TextContainerUpgrade) => true)
  waitForBridge.mockResolvedValue({
    createStartUpPageContainer: startup,
    rebuildPageContainer: rebuild,
    textContainerUpgrade: text,
    onEvenHubEvent: vi.fn(),
    onDeviceStatusChanged: vi.fn(),
  })
  const app = {output: async (callback: typeof render) => { render = callback }} as unknown as FlowReadApp
  await connectTestGlasses(app)

  await render({word: 'First', status: 'Paused · 505 WPM target'})
  await render({word: 'First', status: ''})
  documentState.hidden = true
  await render({word: 'Second', status: ''})
  await render({word: 'Second', status: 'Paused · 499 WPM sent · 505 target'})
  expect(startup.mock.calls[0][0].imageObject ?? []).toHaveLength(0)
  expect(rebuild).not.toHaveBeenCalled()
  const words = text.mock.calls.filter(([update]) => update.containerName === 'word').map(([update]) => update.content?.trim())
  expect(words).toEqual(['First', 'First', 'Second', 'Second'])
})

it('keeps the same styled container through playback and pause and rebuilds only for a size change', async () => {
  vi.stubGlobal('window', globalThis)
  const hidden = {hidden: true}
  vi.stubGlobal('document', hidden)
  let render: (frame: HeadsetFrame) => Promise<void> = async () => {}
  const startup = vi.fn(async (_page: CreateStartUpPageContainer) => StartUpPageCreateResult.success)
  const rebuild = vi.fn(async (_page: RebuildPageContainer) => true)
  const image = vi.fn(async (_frame: ImageRawDataUpdate) => ImageRawDataUpdateResult.success)
    .mockResolvedValueOnce(ImageRawDataUpdateResult.sendFailed)
  waitForBridge.mockResolvedValue({createStartUpPageContainer: startup, rebuildPageContainer: rebuild,
    updateImageRawData: image, textContainerUpgrade: vi.fn(async () => true),
    onEvenHubEvent: vi.fn(), onDeviceStatusChanged: vi.fn()})
  const app = {output: async (callback: typeof render) => {
    render = callback
    await render({word: 'Saved', status: 'Paused', wordSize: 40})
  }} as unknown as FlowReadApp
  await connectTestGlasses(app)
  expect(startup.mock.calls[0][0].imageObject?.[0]).toMatchObject({width: 216, height: 48})
  await render({word: 'First', status: '', wordSize: 40, nextWord: 'Second'})
  await render({word: 'Second', status: '', wordSize: 40})
  await render({word: 'Second', status: 'Paused', wordSize: 40})
  expect(rebuild).not.toHaveBeenCalled()
  expect(image.mock.calls.map(([frame]) => frame.toJson().imageData)).toEqual([[40], [40], [40], [40], [40]])
  await render({word:'Second',status:'Jeff · Listening',wordSize:40,assistantStatus:true})
  await render({word:'Second',status:'Jeff · Working',wordSize:40,assistantStatus:true})
  expect(image).toHaveBeenCalledTimes(5)
  await render({word: 'Reading', status: '48 px · Scroll to adjust', wordSize: 48})
  expect(rebuild).toHaveBeenCalledOnce()
  expect(rebuild.mock.calls[0][0].imageObject?.[0]).toMatchObject({width: 256, height: 56})
  expect(image.mock.lastCall?.[0].toJson().imageData).toEqual([48])
})

it('retries a rejected styled word from a ring tap without replacing the image container', async () => {
  vi.stubGlobal('window', globalThis)
  const frame = {word: 'Saved', status: '', wordSize: 40} satisfies HeadsetFrame
  let render: (frame: HeadsetFrame) => Promise<void> = async () => {}
  let sendEvent: (event: EvenHubEvent) => void = () => {}
  const rebuild = vi.fn(async () => true)
  const image = vi.fn(async (_update: ImageRawDataUpdate) => ImageRawDataUpdateResult.success)
  const text = vi.fn(async (_update: TextContainerUpgrade) => true)
  const reportDisplayError = vi.fn()
  waitForBridge.mockResolvedValue({
    createStartUpPageContainer: vi.fn(async () => StartUpPageCreateResult.success),
    rebuildPageContainer: rebuild, updateImageRawData: image, textContainerUpgrade: text,
    onEvenHubEvent: (callback: typeof sendEvent) => { sendEvent = callback },
    onDeviceStatusChanged: vi.fn(),
  })
  const app = {
    output: async (callback: typeof render) => { render = callback; await render(frame) },
    action: async () => render(frame),
    reportDisplayError,
  } as unknown as FlowReadApp
  await connectTestGlasses(app)
  image.mockResolvedValueOnce(ImageRawDataUpdateResult.sendFailed)
  await expect(render({...frame, word: 'Next'})).rejects.toThrow('Glasses missed a styled word update')
  expect(text.mock.lastCall?.[0].content).toContain('Tap to retry')
  expect(reportDisplayError).toHaveBeenLastCalledWith('sendFailed')
  sendEvent({sysEvent: {eventType: OsEventTypeList.CLICK_EVENT}} as EvenHubEvent)
  await vi.waitFor(() => expect(reportDisplayError).toHaveBeenLastCalledWith())
  expect(rebuild).not.toHaveBeenCalled()
  expect(image.mock.calls.map(([update]) => update.containerID)).toEqual([3, 3, 3])
  expect(text.mock.lastCall?.[0].content?.trim()).toBe('')
})

it('clears the whole paused view before playing and ignores late assistant or cover content during playback', async () => {
  vi.stubGlobal('window', globalThis)
  vi.stubGlobal('document', {hidden:true})
  let render!: (frame:HeadsetFrame)=>Promise<void>
  const rebuild=vi.fn(async (_page:RebuildPageContainer)=>true)
  const upgrade=vi.fn(async (_item:TextContainerUpgrade)=>true)
  waitForBridge.mockResolvedValue({
    createStartUpPageContainer:vi.fn(async()=>StartUpPageCreateResult.success),
    rebuildPageContainer:rebuild,textContainerUpgrade:upgrade,onEvenHubEvent:vi.fn(),onDeviceStatusChanged:vi.fn(),
  })
  await connectTestGlasses({output:async (show:typeof render)=>{
    render=show
    await show({word:'boats',titles:'The Quiet Coast',status:'Paused · 505 WPM'})
  }} as unknown as FlowReadApp)
  const noisy={playing:true as const,assistantStatus:true as const,titles:'A chapter',status:'Jeff · Listening',lines:['Cover available']}
  await render({...noisy,word:'boats'})
  expect(rebuild).toHaveBeenCalledTimes(1)
  const lit=rebuild.mock.calls[0][0].textObject?.map(i=>i.content?.trim()).filter(Boolean)
  expect(lit).toEqual(['boats'])
  await render({...noisy,word:'crossed'})
  expect(upgrade.mock.calls.map(([v])=>v.content?.trim())).toEqual(['crossed'])
  await render({word:'crossed',titles:'The Quiet Coast',status:'Paused · 505 WPM'})
  expect(upgrade.mock.calls.map(([v])=>v.content?.trim())).toContain('The Quiet Coast')
})

it('preserves the redesigned word slot on play and pause without resending the same image', async () => {
  vi.stubGlobal('window', globalThis)
  let render!: (frame:HeadsetFrame)=>Promise<void>
  const rebuild = vi.fn(async (_page:RebuildPageContainer)=>true)
  const image = vi.fn(async()=>ImageRawDataUpdateResult.success)
  const text = vi.fn(async (_item:TextContainerUpgrade)=>true)
  waitForBridge.mockResolvedValue({createStartUpPageContainer:vi.fn(async()=>StartUpPageCreateResult.success),
    rebuildPageContainer:rebuild,updateImageRawData:image,textContainerUpgrade:text,
    onEvenHubEvent:vi.fn(),onDeviceStatusChanged:vi.fn()})
  const paused = {word:'Coast',wordSize:40 as const,status:'Paused',design:{kind:'reader' as const,
    scope:'A Distant Shore',title:'The Coast',word:'Coast',size:40,foot:'350 WPM'}}
  await connectTestGlasses({output:async (show:typeof render)=>{render=show;await show(paused)}} as unknown as FlowReadApp)
  expect(rebuild).toHaveBeenCalledOnce()
  expect(image).toHaveBeenCalledOnce()
  await render({word:'Coast',wordSize:40,status:'',playing:true})
  expect(rebuild).toHaveBeenCalledOnce()
  expect(image).toHaveBeenCalledOnce()
  expect(text.mock.calls.find(([item])=>item.containerName==='scope')?.[0].content).toBe('\u200b')
  await render({word:'was',wordSize:40,status:'',playing:true})
  await render({...paused,word:'was',design:{...paused.design,word:'was'}})
  expect(rebuild).toHaveBeenCalledOnce()
  expect(image).toHaveBeenCalledTimes(2)
  expect(text.mock.calls.filter(([item])=>item.containerName==='scope').at(-1)?.[0].content).toBe('A Distant Shore')
})

it('routes a context swipe to the passage even during a dedicated assistant conversation', async () => {
  vi.stubGlobal('window',globalThis)
  let sendEvent!: (event:EvenHubEvent)=>void
  const cardInput=vi.fn(async()=>true)
  const action=vi.fn(async()=>{})
  waitForBridge.mockResolvedValue({createStartUpPageContainer:vi.fn(async()=>StartUpPageCreateResult.success),
    rebuildPageContainer:vi.fn(async()=>true),onEvenHubEvent:(handle:typeof sendEvent)=>{sendEvent=handle},onDeviceStatusChanged:vi.fn()})
  await connectTestGlasses({output:async (show:(frame:HeadsetFrame)=>Promise<void>)=>{
    await show({word:'shore',status:'Scroll',design:{kind:'passage',context:{before:'The',word:'shore',after:'was quiet'}}})
  },readingAssistant:{active:()=>true,listening:()=>false,cardInput},action} as unknown as FlowReadApp)
  sendEvent({sysEvent:{eventType:OsEventTypeList.SCROLL_BOTTOM_EVENT}} as EvenHubEvent)
  await vi.waitFor(()=>expect(action).toHaveBeenCalledExactlyOnceWith('advance'))
  expect(cardInput).not.toHaveBeenCalled()
})
