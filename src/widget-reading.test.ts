import {afterEach,expect,it,vi} from 'vitest'
import {widgetPublisher, type WidgetReading} from './widget-reading'
import type {Gateway} from './kavita'

afterEach(()=>vi.unstubAllGlobals())
it('keeps a newer book when a previous POST completes late and retries offline state after relaunch',async()=>{
  const storage=new Map<string,string>()
  vi.stubGlobal('localStorage',{getItem:(k:string)=>storage.get(k),setItem:(k:string,v:string)=>storage.set(k,v),removeItem:(k:string)=>storage.delete(k)})
  let release!:()=>void
  const send=vi.fn().mockImplementationOnce(()=>new Promise<void>(r=>{release=r})).mockRejectedValueOnce(Error('offline')).mockResolvedValue(undefined)
  const gateway=()=>({url:'https://reader.test',publishWidget:send}) as unknown as Gateway
  const pub=widgetPublisher(gateway)
  const first:WidgetReading={id:'1',title:'First',edition:'a',openedAt:1,savedAt:1,index:0,spine:1,wpm:200,chapter:'One',fraction:0,complete:false}
  pub.update(first)
  pub.update({...first,id:'2',title:'Second',openedAt:2})
  release()
  await vi.waitFor(()=>expect(send).toHaveBeenCalledTimes(2))
  const fresh=widgetPublisher(gateway)
  await fresh.flush()
  expect(send.mock.lastCall?.[0].title).toBe('Second')
  expect(storage.size).toBe(0)
})
