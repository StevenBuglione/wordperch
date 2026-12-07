import {afterEach,expect,it,vi} from 'vitest'
import type {FlowReadApp,HeadsetFrame} from './app'
import {attachNativeHost} from './perch-host'

vi.mock('./glasses-layout', () => ({
  compose: async (view: {title?:string;word?:string}) => ({
    parts:[{name:'word',x:24,y:52,w:504,h:52,text:view.title ?? view.word}],
  }),
}))

afterEach(() => vi.unstubAllGlobals())

it('publishes contextual actions with each direct page and dispatches selections by ID', async () => {
  const window = new EventTarget()
  vi.stubGlobal('window',window)
  const postMessage = vi.fn()
  const action = vi.fn(async () => {})
  const scrollBatch = vi.fn(async () => true)
  let draw: ((frame: HeadsetFrame) => Promise<void>) | undefined
  const app = {
    output: async (callback: typeof draw) => { draw = callback },
    setHeadsetInput: vi.fn(),
    action,
    scrollBatch,
    readingAssistant: {active: () => false, presenting: () => false, choosingBook: () => false, cardInput: async () => false},
  } as unknown as FlowReadApp

  attachNativeHost(app,{postMessage})
  const signal = (command:string) => window.dispatchEvent(new CustomEvent('perch-input',{detail:command}))
  signal('direct')
  signal('start')
  await vi.waitFor(() => expect(draw).toBeDefined())

  await draw!({word:'Chapter 2',status:'Paused',design:{kind:'reader',word:'sandworm'}})
  expect(postMessage.mock.lastCall?.[0].menu).toEqual([
    {id:15,label:'Quick actions'}, {id:14,label:'Talk to assistant'}, {id:4,label:'Library'},
  ])

  signal('menu:4')
  await vi.waitFor(() => expect(action).toHaveBeenCalledWith('library'))
  await draw!({word:'Library',status:'Choose a book',design:{kind:'menu',title:'Library'}})
  expect(postMessage.mock.lastCall?.[0].menu).toEqual([
    {id:15,label:'Quick actions'}, {id:14,label:'Talk to assistant'}, {id:9,label:'Back to book'},
  ])

  for (let n = 0; n < 12; n++) signal('down')
  signal('menu:15')
  await vi.waitFor(() => expect(action).toHaveBeenCalledWith('quick-menu'))
  expect(scrollBatch.mock.calls).toEqual([['advance',12]])
  expect(action.mock.calls).toEqual([['library'],['quick-menu']])
  expect(scrollBatch.mock.invocationCallOrder[0]).toBeLessThan(action.mock.invocationCallOrder[1])
})

it('handles a direct voice turn and shows why an empty capture cannot answer', async () => {
  const window = new EventTarget() as EventTarget & {
    perchVoiceTurn: (text:string) => Promise<boolean>
    perchCaptureResult: (mode:string, encoded:string, hasSamples:boolean) => Promise<boolean>
    perchVoiceStatus: (state:string) => void
  }
  vi.stubGlobal('window',window)
  const postMessage = vi.fn()
  const start = vi.fn(() => true)
  const turn = vi.fn(async () => true)
  const assistant = {choosingBook:()=>false,presenting:()=>false,heardSpeech:vi.fn(), directProcessing:vi.fn(), microphoneError:vi.fn()}
  const app = {
    output: async () => {},
    setHeadsetInput: vi.fn(),
    openReadingAssistant:start,
    directVoiceTurn:turn,
    readingAssistant:assistant,
  } as unknown as FlowReadApp
  attachNativeHost(app,{postMessage})
  const signal = (command:string) => window.dispatchEvent(new CustomEvent('perch-input',{detail:command}))
  signal('direct')
  signal('start')
  signal('menu:14')
  await vi.waitFor(() => expect(postMessage).toHaveBeenCalledWith({capture:'assistant'}))
  expect(start).toHaveBeenCalledWith(true,false,false,true)

  window.perchVoiceStatus('listening')
  expect(assistant.heardSpeech).toHaveBeenCalledOnce()
  expect(await window.perchCaptureResult('assistant','',true)).toBe(true)
  expect(assistant.directProcessing).toHaveBeenCalledOnce()
  expect(await window.perchVoiceTurn('What is my reading speed?')).toBe(true)
  expect(turn).toHaveBeenCalledWith('What is my reading speed?')

  signal('hold')
  await vi.waitFor(() => expect(start).toHaveBeenCalledTimes(2))
  expect(await window.perchCaptureResult('assistant','',false)).toBe(true)
  expect(assistant.microphoneError).toHaveBeenCalledWith(expect.stringContaining('didn’t hear you'))
})

it('reuses a completed direct assistant session for one follow-up and closes on silence',async()=>{
  const window = new EventTarget() as EventTarget & {
    perchPrepareFollowUp:()=>boolean
  }
  vi.stubGlobal('window',window)
  const assistant = {readyForDirectFollowUp:vi.fn(()=>true),continueDirectCapture:vi.fn(()=>true),close:vi.fn()}
  const app={output:vi.fn(async()=>{}),setHeadsetInput:vi.fn(),readingAssistant:assistant}
  attachNativeHost(app as unknown as FlowReadApp,{postMessage:vi.fn()})
  const input=(detail:string)=>window.dispatchEvent(new CustomEvent('perch-input',{detail}))
  expect(window.perchPrepareFollowUp()).toBe(false)
  input('direct')
  input('start')
  await vi.waitFor(()=>expect(app.output).toHaveBeenCalledOnce())
  expect(window.perchPrepareFollowUp()).toBe(true)
  expect(window.perchPrepareFollowUp()).toBe(false)
  input('follow-up-ended')
  await vi.waitFor(()=>expect(assistant.close).toHaveBeenCalledExactlyOnceWith(false))
})

it('keeps the passage menu stable and lets R1 scroll while Jeff captures or shows a reply',async()=>{
  const window = new EventTarget() as EventTarget & {perchPrepareFollowUp:()=>boolean}
  vi.stubGlobal('window',window)
  let active = false
  let presenting = true
  let draw: ((frame:HeadsetFrame)=>Promise<void>) | undefined
  const postMessage = vi.fn()
  const action = vi.fn(async()=>{})
  const scrollBatch = vi.fn(async()=>true)
  const assistant = {
    active:()=>active, presenting:()=>presenting, choosingBook:()=>false,
    readyForDirectFollowUp:()=>active, continueDirectCapture:()=>true,
    cardInput:vi.fn(async()=>true), scroll:vi.fn(),
    close:vi.fn(()=>{active=false}),
  }
  const app = {output:async (callback:typeof draw)=>{draw=callback},setHeadsetInput:vi.fn(),action,scrollBatch,
    readingAssistant:assistant}
  attachNativeHost(app as unknown as FlowReadApp,{postMessage})
  const input=(detail:string)=>window.dispatchEvent(new CustomEvent('perch-input',{detail}))
  input('direct')
  input('start')
  await vi.waitFor(()=>expect(draw).toBeDefined())
  const passage:HeadsetFrame = {word:'sandworm',status:'Tap to read here',design:{kind:'passage',title:'Read in context'}}
  await draw!({word:'sandworm',status:'Paused',design:{kind:'reader',word:'sandworm'}})
  active = true
  expect(window.perchPrepareFollowUp()).toBe(true)
  input('down')
  await vi.waitFor(()=>expect(action).toHaveBeenCalledExactlyOnceWith('advance'))
  action.mockClear()

  await draw!(passage)
  const menu = postMessage.mock.lastCall?.[0].menu
  expect(menu.at(-1)).toEqual({id:9,label:'Back to book'})

  presenting = false
  await draw!({...passage,assistantStatus:true})
  expect(postMessage.mock.lastCall?.[0].menu).toEqual(menu)
  input('down')
  await vi.waitFor(()=>expect(action).toHaveBeenCalledExactlyOnceWith('advance'))
  input('up')
  input('up')
  await vi.waitFor(()=>expect(scrollBatch).toHaveBeenCalledExactlyOnceWith('rewind',2))
  expect(assistant.cardInput).not.toHaveBeenCalled()
  expect(assistant.scroll).not.toHaveBeenCalled()
  expect(assistant.close).not.toHaveBeenCalled()

  input('follow-up-ended')
  input('tap')
  await vi.waitFor(()=>expect(action).toHaveBeenLastCalledWith('toggle'))
  expect(assistant.close).toHaveBeenCalledExactlyOnceWith(false)
  expect(assistant.close.mock.invocationCallOrder[0]).toBeLessThan(action.mock.invocationCallOrder[1])
})
