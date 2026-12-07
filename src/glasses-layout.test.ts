import {expect,it,vi} from 'vitest'
import {measureTextWrap} from '@evenrealities/pretext'
import {browseWords} from './browse-words'
import {nativeDisplay, type Layout} from './glasses-layout'
import {readingWords} from './words'
import type {EvenAppBridge, MenuContainerProperty} from '@evenrealities/even_hub_sdk'

it('changes a menu selection with one text update and leaves its heading in place',async()=>{
  const bridge={rebuildPageContainer:vi.fn(async()=>true),updateImageRawData:vi.fn(async()=>'success'),textContainerUpgrade:vi.fn(async()=>true)}
  const render=nativeDisplay(bridge as unknown as EvenAppBridge,{} as MenuContainerProperty,true)
  const frame=(rows:string):Layout=>({width:576,parts:[
    {name:'heading0',x:24,y:53,w:288,h:46,image:new Uint8Array([1]),key:'Library'},
    {name:'rows',x:24,y:102,w:528,h:143,text:rows},
  ]})
  await render(frame('›  By title\n    By author'))
  vi.clearAllMocks()
  await render(frame('    By title\n›  By author'))
  expect(bridge.textContainerUpgrade).toHaveBeenCalledTimes(1)
  expect(bridge.rebuildPageContainer).not.toHaveBeenCalled()
  expect(bridge.updateImageRawData).not.toHaveBeenCalled()
})

it('keeps the paused system word within the G2 six-text-container budget',async()=>{
  const {compose}=await import('./glasses-layout')
  const frame=await compose({kind:'reader',scope:'Dune',title:'Chapter 6',word:'sandworm',
    meter:'Chapter 20% · 3 min',bookMeter:'Book 12% · 2h',foot:'350 WPM',agent:'Jeff'})
  expect(frame.parts.filter(part=>part.text)).toHaveLength(6)
  const word=frame.parts.find(part=>part.name==='word')
  expect(word?.text?.trim()).toBe('sandworm')
  expect(word?.left).toBeGreaterThan(200)
  expect(word!.y+word!.h/2).toBe(144)
})

it('keeps the direct G2 reader geometry while hiding playback details',async()=>{
  const {compose}=await import('./glasses-layout')
  const playing=await compose({kind:'playing',word:'sandworm',keepReaderSlots:true})
  const paused=await compose({kind:'reader',word:'sandworm',scope:'Dune',title:'Chapter 4',foot:'410 WPM',
    keepReaderSlots:true})
  const geometry=(layout:Layout)=>layout.parts.map(({name,x,y,w,h})=>({name,x,y,w,h}))
  expect(geometry(playing)).toEqual(geometry(paused))
  expect(playing.parts.slice(1).map(part=>part.text)).toEqual(Array(5).fill('\u200b'))
  expect(paused.parts[1].text).toBe('Dune')
})

it('scrolls Read in Context with text-only updates and fixed container geometry',async()=>{
  const {compose}=await import('./glasses-layout')
  const bridge={rebuildPageContainer:vi.fn(async()=>true),updateImageRawData:vi.fn(async()=>'success'),textContainerUpgrade:vi.fn(async()=>true)}
  const render=nativeDisplay(bridge as unknown as EvenAppBridge,{} as MenuContainerProperty,true)
  const view={kind:'passage' as const,scope:'Dune',title:'Read in context',foot:'Tap to read here'}
  await render(await compose({...view,context:{before:'',word:'The',after:'sandworm approached.'}}))
  vi.clearAllMocks()
  await render(await compose({...view,context:{before:'The',word:'sandworm',after:'approached.'}}))
  expect(bridge.textContainerUpgrade).toHaveBeenCalledTimes(3)
  expect(bridge.rebuildPageContainer).not.toHaveBeenCalled()
  expect(bridge.updateImageRawData).not.toHaveBeenCalled()
})

it('fits both lines of surrounding text inside the G2 padding without clipping the focus or footer',async()=>{
  const {compose}=await import('./glasses-layout')
  const source = 'The patient readers followed the narrow trail across the broad valley and past the old orchard. '.repeat(10)
  const {tokens} = readingWords(source)
  const {design} = browseWords(source,tokens,Math.floor(tokens.length/2))
  const layout = await compose({...design,scope:'A long book title '.repeat(20),agent:'Jeff · Reading a passage '.repeat(20)})
  const padding = 4
  let previousBottom = 0
  for (const part of layout.parts) {
    const {height,lineCount} = measureTextWrap(part.text!,part.w - 2 * padding)
    expect(part.h,part.name).toBeGreaterThanOrEqual(height + 2 * padding)
    expect(part.y,part.name).toBeGreaterThanOrEqual(previousBottom)
    previousBottom = part.y + part.h
    if (part.name === 'before' || part.name === 'after') expect(lineCount).toBe(2)
    if (part.name === 'word') expect(part.y + part.h / 2).toBe(144)
  }
  expect(previousBottom).toBeLessThanOrEqual(288)
})
