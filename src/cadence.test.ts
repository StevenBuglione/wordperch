import {afterEach,expect,it,vi} from 'vitest'
import {startCadence} from './cadence'

afterEach(()=>{vi.useRealTimers();vi.unstubAllGlobals()})

it('uses the native clock and gives the next word a regular deadline when rendering takes time',async()=>{
  vi.useFakeTimers()
  vi.stubGlobal('window',{setTimeout:vi.fn(),clearTimeout:vi.fn()})
  const wait = vi.fn((ms:number)=>new Promise<boolean>(resolve=>setTimeout(()=>resolve(true),ms)))
  const shown:number[] = []
  const stop = startCadence(150,async()=>{
    shown.push(performance.now())
    await new Promise(resolve=>setTimeout(resolve,42))
    return true
  },wait)
  await vi.advanceTimersByTimeAsync(1500)
  stop()
  expect(shown).toHaveLength(10)
  expect(shown.slice(1).map((time,index)=>time-shown[index])).toEqual(Array(9).fill(150))
  expect(window.setTimeout).not.toHaveBeenCalled()
})

it('uses the bitmap acknowledgment to budget for the next transfer',async()=>{
  vi.useFakeTimers()
  const wait = (ms:number)=>new Promise<boolean>(resolve=>setTimeout(()=>resolve(true),ms))
  const delivered:number[] = []
  const stop = startCadence(150,async()=>{
    await wait(120)
    delivered.push(performance.now())
    return true
  },wait,true)
  await vi.advanceTimersByTimeAsync(1500)
  stop()
  expect(delivered).toHaveLength(9)
  expect(delivered.slice(1).map((time,index)=>time-delivered[index])).toEqual(Array(8).fill(150))
})
