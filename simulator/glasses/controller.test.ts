import {afterEach,expect,it,vi} from 'vitest'
import {Walkthrough} from './controller'
import {lookup,scenes} from './scenes'

afterEach(()=>vi.useRealTimers())
it('exercises every review screen with valid actions and preserves the initial edition binding',()=>{
  const m=new Walkthrough(()=>{})
  for(const s of scenes){
    m.reset(s.id,true)
    for(const o of m.view().options||[])expect(o.to==='@back'||lookup.has(o.to||'')).toBe(true)
  }
  m.reset('widget-card',true);const jacket=m.view().jacket
  expect(jacket).toMatch(/^data:image\/png;base64,/)
  m.reset('widget-other',true);expect(m.view().jacket).not.toBe(jacket)
  m.reset('widget-empty',true);expect(m.view().jacket).toBe('')
})
it('shows only the reading word during styled and firmware playback, including while Jeff listens',()=>{
  const m=new Walkthrough(()=>{})
  for(const id of ['play','play-listening','fast-play']){
    m.reset(id,true);const v=m.view()
    expect(Object.keys(v).sort()).toEqual(['kind','size','word'])
    const at=m.reader.index;m.tap()
    expect(m.id).toBe('reader');expect(m.reader.index).toBe(at)
    expect(m.view().bookMeter).toContain('Book')
  }
})
it('keeps real R1 choices, the correct source and the original place on cancellation',()=>{
  const m=new Walkthrough(()=>{});m.reset('reader',true)
  m.go('library');m.scroll(1);m.tap();m.scroll(1);m.tap()
  expect(m.id).toBe('authors')
  m.scroll(1);m.tap();m.tap();expect(m.id).toBe('edition')
  expect(m.reader.book).toBe('atlas')
  m.tap();expect(m.id).toBe('check');m.tap()
  expect(m.position()).toEqual({book:'coast',chapter:'The Harbour',index:1})
  m.go('question');m.scroll(1);m.tap();expect(m.id).toBe('incorrect')
  m.tap();expect(m.id).toBe('quiz-source');m.tap();expect(m.id).toBe('incorrect')
})
it('commits the downloaded edition and changes speed without losing the word',()=>{
  vi.useFakeTimers()
  const m=new Walkthrough(()=>{});m.reset('morgan')
  m.tap();m.tap();vi.advanceTimersByTime(5500)
  expect(m.id).toBe('reader');expect(m.reader.book).toBe('atlas')
  expect(m.reader.cached.has('atlas')).toBe(true)
  m.go('speed');m.scroll(-1);m.tap();expect(m.reader.wpm).toBe(360)
  const at=m.reader.index;m.tap();vi.advanceTimersByTime(180);m.tap()
  expect(m.reader.index).toBe(at+1)
})

it('uses the same search candidates and retained chapter for a spoken choice and an R1 tap',()=>{
  for(const ring of [true,false]){
    const m=new Walkthrough(()=>{});m.reset('reader',true)
    m.say("Let's open Fiction to chapter two and set the speed to 390")
    expect(m.id).toBe('clarify');expect(m.view().options).toHaveLength(2)
    if(ring){m.scroll(1);m.tap()}else m.say('the second one')
    expect(m.id).toBe('reader');expect(m.reader.book).toBe('alice')
    expect(m.reader.chapter).toBe('The Pool of Tears');expect(m.reader.wpm).toBe(390)
    m.say('find Morgan Hale');expect(m.view().options?.map(o=>o.label)).toEqual(['An Atlas of Tides'])
    m.say('find Imaginary author');expect(m.id).toBe('no-results')
  }
})
it('keeps source, original dictated words and an explicitly accepted change separate',()=>{
  const m=new Walkthrough(()=>{});m.reset('reader',true)
  m.say('Take a note: I count six boats.');expect(m.reader.noteQuote).toBe('Seven boats crossed at dusk.')
  m.scroll(1);m.tap();expect(m.id).toBe('note-review');m.tap()
  expect(m.reader.note).toBe('I count seven boats.');expect(m.reader.originalNote).toBe('I count six boats.')
  m.say('compare my note with the passage');expect(m.id).toBe('compare');expect(m.view().options?.[0].label).toContain('seven')
})

it('advances first-open byte progress without moving the destination or committing a canceled download',()=>{
  vi.useFakeTimers()
  const m=new Walkthrough(()=>{});m.reset('reader');m.go('morgan');m.tap();m.tap()
  vi.advanceTimersByTime(1100);expect(m.id).toBe('transfer')
  const first=m.view().progress;vi.advanceTimersByTime(420)
  expect(m.view().progress).toBeGreaterThan(first!);expect(m.view().detail).toContain('of 305 KiB')
  m.tap();vi.advanceTimersByTime(4000)
  expect(m.reader.book).toBe('coast');expect(m.reader.cached.has('atlas')).toBe(false)
})
