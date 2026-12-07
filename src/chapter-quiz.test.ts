import {measureTextWrap} from '@evenrealities/pretext'
import {afterEach,expect,it,vi} from 'vitest'
import {prepareQuiz,quizSources,quizTextPages} from './chapter-quiz'
import {compose} from './glasses-layout'
import type {Gateway} from './kavita'
import type {Quiz} from './notebook'
import {cached} from './storage'

vi.mock('./storage',()=>({cached:{read:vi.fn(),write:vi.fn()}}))
afterEach(()=>{vi.unstubAllGlobals();vi.resetAllMocks()})

const excerpt = 'The keeper lit three lamps as dusk fell. The ferry left the pier when the bell rang.'
const context = {anchor:{edition:'coast'},chapterStart:0,cutoff:excerpt.length,source:excerpt}
const quiz = (question:string):Quiz => ({question,choices:['The keeper','The captain'],answer:0,evidence:excerpt})

it('requests the whole quiz before returning question one and reuses it offline',async()=>{
  vi.stubGlobal('navigator',{onLine:true})
  const items = [quiz('Who lit the lamps?'),quiz('Who saw dusk fall?'),quiz('Who stayed at the pier?')]
  let finish!: (items:Quiz[]) => void
  const chapterQuiz = vi.fn(()=>new Promise<Quiz[]>(resolve=>{finish=resolve}))
  const oldQuiz = vi.fn()
  const gateway = {url:'https://library.test',chapterQuiz,quiz:oldQuiz} as unknown as Gateway
  const options = {model:'test',difficulty:'easy'} as const
  const signal = new AbortController().signal
  vi.mocked(cached.read).mockResolvedValue(undefined)
  vi.mocked(cached.write).mockResolvedValue('stored')
  const ready = vi.fn()
  const pending = prepareQuiz(context,gateway,options,undefined,signal).then(items=>{ready();return items})
  await vi.waitFor(()=>expect(chapterQuiz).toHaveBeenCalledExactlyOnceWith(quizSources(excerpt).map(source=>source.text),options,signal))
  expect(ready).not.toHaveBeenCalled()
  finish(items)
  const prepared = await pending
  expect(prepared.map(item=>item.quiz)).toEqual(items)
  expect(oldQuiz).not.toHaveBeenCalled()
  const [key,stored] = vi.mocked(cached.write).mock.calls[0]
  vi.mocked(cached.read).mockImplementation(async id=>id===key?stored as never:undefined)
  vi.stubGlobal('navigator',{onLine:false})
  expect(await prepareQuiz(context,gateway,options,undefined,signal)).toEqual(prepared)
  expect(chapterQuiz).toHaveBeenCalledTimes(1)
})

it('keeps all words across multiple readable glasses pages',async()=>{
  const text = ('The keeper counted the fishing boats and watched the lights go out along the harbor. '.repeat(8)).trim()
  const pages = quizTextPages(text)
  expect(pages.length).toBeGreaterThan(1)
  expect(pages.join(' ').replace(/\s+/g,' ')).toBe(text)
  for (const page of pages) {
    const layout = await compose({kind:'text-page',scope:'Question 1 of 3',title:'Supporting quotation',body:page,foot:'Swipe or tap to read on'})
    const part = layout.parts.find(part=>part.name==='pageBody')!
    const {lineCount,height} = measureTextWrap(part.text!,part.w-8)
    expect(part.text).toBe(page)
    expect(lineCount).toBeLessThanOrEqual(5)
    expect(height+8).toBeLessThanOrEqual(part.h)
  }
})
