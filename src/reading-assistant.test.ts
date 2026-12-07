import { afterEach, describe, expect, it, vi } from 'vitest'
import type { Gateway } from './kavita'
import { conversationExcerpt, createReadingAssistant, removeWakePhrase } from './reading-assistant'

const sentence = 'The keeper lit the lamp at dusk. Seven boats came home.'
const anchor = {edition:'edition', title:'The Harbor', chapter:'First chapter', quote:sentence, position:42}

function setup(overrides: Partial<Parameters<typeof createReadingAssistant>[0]> = {}) {
  const answer = vi.fn().mockResolvedValue({reply:'The lamp guided the boats.',evidence:'The keeper lit the lamp at dusk.'})
  const transcribe = vi.fn().mockResolvedValue('Hey Fern, what happened?')
  const resume = vi.fn()
  const pause = vi.fn()
  const save = vi.fn().mockResolvedValue(undefined)
  const view = vi.fn()
  const assistant = createReadingAssistant({gateway:() => ({readingTurn:answer,transcribeAssistant:transcribe}) as unknown as Gateway,
    name:()=>'Fern', snapshot:() => ({source:sentence,anchor,quiz:{difficulty:'standard',model:'cli:codex:example'}}),
    pause, resume, changed:view, save, wakeWords:() => ['Fern'], ...overrides})
  return {assistant, answer, transcribe, resume, pause, save, view}
}

afterEach(() => vi.useRealTimers())

it('opens Jeff Live on the glasses, accepts natural dictation and returns the actual filing receipt', async () => {
  let version = 0
  const tvLive = vi.fn(async (change:Record<string,unknown>) => {
    if (change.action === 'draft' || change.action === 'save') version++
    return {version, draftVersion:version,open:true,draft:change.action === 'save' ? {state:'saved',receipt:'Saved to The Harbor, First chapter.'} : undefined}
  })
  const polishNote = vi.fn().mockResolvedValue({body:'The lamp helped the boats.'})
  const {assistant} = setup({gateway:() => ({tvLive,polishNote}) as unknown as Gateway})
  assistant.start(true,false,false,true)
  await assistant.turn('Help me make a note on TV')
  await assistant.turn('I think the lamp helped the boats.')
  await assistant.turn('Shorten the note')
  await assistant.turn('Save it')
  expect(tvLive.mock.calls.map(([change])=>change.action).filter(action=>action!=='stage' && action!=='status')).toEqual(['open','draft','draft','save'])
  expect(tvLive.mock.calls.find(([change])=>change.action==='draft')?.[0]).toMatchObject({
    body:'The lamp helped the boats.', original:'I think the lamp helped the boats.', anchor
  })
  expect(polishNote).toHaveBeenCalledTimes(2)
  assistant.close(false)
})

it('interrupts a spoken TV reply and keeps the voice connection for the next turn', async () => {
  const tvLive = vi.fn(async (_change:Record<string,unknown>) => ({version:1,draftVersion:0,open:true}))
  const speak = vi.fn((_text:string, signal:AbortSignal, _progress?: (ratio:number) => void, _connection?:AbortSignal) =>
    new Promise<boolean>(resolve => signal.addEventListener('abort',() => resolve(false),{once:true})))
  const {assistant,view} = setup({gateway:() => ({tvLive}) as unknown as Gateway,speak})
  assistant.start(true)
  const turn = assistant.turn('Help me make a note on TV')
  await vi.waitFor(() => expect(speak).toHaveBeenCalledOnce())
  const [,speech,,connection] = speak.mock.calls[0]
  expect(assistant.interruptReply()).toBe(true)
  expect(speech.aborted).toBe(true)
  expect(connection?.aborted).toBe(false)
  await turn
  expect(view.mock.lastCall?.[0].phase).toBe('listening')
  assistant.close(false)
  expect(connection?.aborted).toBe(true)
})

it('queues an interrupted TV save on iPhone with the same note identity', async () => {
  const tvLive = vi.fn(async (change:Record<string,unknown>) => {
    if (change.action === 'save') throw new TypeError('Network disconnected')
    return {version:1,draftVersion:1,open:true,bookId:'75'}
  })
  const polishNote = vi.fn().mockResolvedValue(undefined)
  const {assistant, save, view} = setup({gateway:() => ({tvLive,polishNote}) as unknown as Gateway})
  assistant.start(true)
  await assistant.turn('Help me make a note on TV')
  await assistant.turn('The lamp brought them home.')
  await assistant.turn('Save it')
  const draft = tvLive.mock.calls.find(([change])=>change.action==='draft')?.[0]
  expect(draft?.draftId).toEqual(expect.any(String))
  expect(save).toHaveBeenCalledExactlyOnceWith(anchor,'The lamp brought them home.',{
    original:'The lamp brought them home.', structured:true, bookId:'75',
  },draft?.draftId)
  expect(view.mock.lastCall?.[0].message).toContain('Saved on iPhone.')
  assistant.close(false)
})

describe('reading conversation', () => {
  it('advances longer replies as native audio plays and respects a manual page turn',async()=>{
    vi.useFakeTimers()
    let progress:((value:number)=>void)|undefined
    let finish!: (ok:boolean)=>void
    const speak:NonNullable<Parameters<typeof createReadingAssistant>[0]['speak']> = (_text,_signal,update)=>{
      progress=update
      return new Promise(resolve=>{finish=resolve})
    }
    const {assistant,answer} = setup({speak})
    const reply = 'The harbor filled as fishing boats returned. '.repeat(19).trim()
    answer.mockResolvedValueOnce({reply,evidence:sentence,heading:'Recap',next:'source'})
    assistant.start(true,false,false,true)
    const reading = assistant.turn('Summarize this chapter')
    await Promise.resolve()
    expect(assistant.frame()?.design?.foot).toMatch(/^1\//)
    progress?.(.8)
    expect(assistant.frame()?.design?.foot).not.toMatch(/^1\//)
    await assistant.cardInput('rewind')
    const page = assistant.frame()?.design?.foot
    progress?.(1)
    expect(assistant.frame()?.design?.foot).toBe(page)
    finish(true)
    await reading
    assistant.close(false)
  })

  it('keeps the complete reply readable while the direct microphone waits for a follow-up', async () => {
    vi.useFakeTimers()
    const reply = 'The keeper counted the fishing boats as they passed the old pier. '.repeat(7) + 'The last sail disappeared beyond the point.'
    const {assistant,answer} = setup()
    answer.mockResolvedValueOnce({reply,evidence:sentence,heading:'Recap',next:'source'})
    assistant.start(true,false,false,true)
    await assistant.turn('Could you recap this chapter?')
    expect(assistant.continueDirectCapture(true)).toBe(true)
    const first = assistant.frame()?.design
    expect(first?.kind).toBe('text-page')
    expect(first?.foot).toContain('Listening')
    const pages = Number(first?.foot?.match(/^1\/(\d+)/)?.[1])
    expect(pages).toBeGreaterThan(1)
    const text = [first?.body]
    for (let page=1;page<pages;page++) {
      expect(await assistant.cardInput('advance')).toBe(true)
      text.push(assistant.frame()?.design?.body)
    }
    expect(text.join(' ').replace(/\s+/g,' ')).toBe(reply)
    expect(assistant.endDirectFollowUp()).toBe(true)
    expect(assistant.frame()?.design?.body).toBe(text.at(-1))
    assistant.close(false)
  })

  it('reviews the requested chapter from the open edition and keeps that topic for follow-ups', async () => {
    vi.useFakeTimers()
    const chapter4 = {...anchor,title:'Dune',chapter:'Chapter 04'}
    const excerpt = 'Chapter 03 describes the keeper guiding the ferry through the storm.'
    const chapterSource = {title:'Dune',chapter:'Chapter 03',edition:'edition',start:0,end:excerpt.length,scope:'chapter',text:excerpt}
    const execute = vi.fn().mockResolvedValue({status:'available',chapterSource})
    const mcp = vi.fn()
    const remember = vi.fn()
    const control = vi.fn()
    const readingTurn = vi.fn().mockResolvedValue({reply:'The keeper guided the ferry.',evidence:excerpt})
    const {assistant,view} = setup({snapshot:()=>({anchor:chapter4,source:'An unrelated event in chapter four.',quiz:{difficulty:'standard'}}),
      gateway:()=>({readingTurn,startReaderTools:mcp}) as unknown as Gateway,tools:{inspect:()=>({revision:'one',screen:'Reader'}),execute},control,remember})
    assistant.start(true,false,false,true)
    await assistant.turn('Can you give me a summary of chapter three?')
    expect(execute).toHaveBeenCalledExactlyOnceWith('read_chapter',{book:'edition',chapter:'3',scope:'read-so-far'},expect.any(AbortSignal))
    expect(readingTurn.mock.lastCall?.slice(0,2)).toEqual(['reading-review',excerpt])
    expect(JSON.parse(readingTurn.mock.lastCall![2]).about).toEqual({title:'Dune',chapter:'Chapter 03',scope:'chapter'})
    expect(view.mock.lastCall?.[0].chapter).toBe('Chapter 03')
    expect(remember).toHaveBeenLastCalledWith(expect.any(String),expect.any(String),'Dune','Chapter 03')
    await assistant.turn('Anything other I should be aware of?')
    expect(readingTurn.mock.lastCall?.slice(0,2)).toEqual(['reading-ask',excerpt])
    await assistant.turn('he bermuda chapter three')
    expect(view.mock.lastCall?.[0].message).toContain('summary of Chapter 3 of Dune, or should I go there?')
    await assistant.turn('Summarize it')
    expect(readingTurn.mock.lastCall?.slice(0,2)).toEqual(['reading-review',excerpt])
    expect(mcp).not.toHaveBeenCalled()
    expect(control).not.toHaveBeenCalled()
    assistant.close(false)
  })

  it('takes the first question with its wake phrase, keeps context and resumes the reader', async () => {
    vi.useFakeTimers()
    const {assistant, answer, pause, resume} = setup()
    expect(assistant.start(true)).toBe(true)
    expect(pause).toHaveBeenCalledOnce()
    const audio = Uint8Array.from([3,5,0,1])
    await assistant.audio(audio.buffer)
    expect([...audio]).toEqual([0,0,0,0])
    await assistant.turn('Why did the boats come home?')
    const [task, source, thought, settings] = answer.mock.lastCall!
    expect(task).toBe('reading-ask')
    expect(source).toBe(sentence)
    expect(settings.model).toBe('cli:codex:example')
    expect(JSON.parse(thought).earlier[0].question).toBe('what happened?')
    expect(assistant.frame()?.word).toBe('Fern')
    await assistant.turn('Keep reading.')
    expect(resume).toHaveBeenCalledExactlyOnceWith(true)
    expect(assistant.active()).toBe(false)
  })

  it('reviews, asks a hard quiz question and sends the question along with the spoken answer', async () => {
    vi.useFakeTimers()
    const {assistant, answer} = setup()
    assistant.start(true)
    await assistant.turn('Review this chapter')
    expect(answer.mock.lastCall?.[0]).toBe('reading-review')
    answer.mockResolvedValueOnce({reply:'Why did the keeper light the lamp?',evidence:sentence})
    await assistant.turn('Quiz me on the hard parts.')
    expect(answer.mock.lastCall?.[0]).toBe('reading-question')
    expect(answer.mock.lastCall?.[3].difficulty).toBe('hard')
    expect(assistant.frame()?.lines?.some(line => line.includes('Seven boats'))).toBe(false)
    await assistant.turn('So the boats could see the harbor.')
    expect(answer.mock.lastCall?.[0]).toBe('reading-grade')
    expect(JSON.parse(answer.mock.lastCall![2]).question).toBe('Why did the keeper light the lamp?')
    assistant.close(false)
  })

  it('saves only on confirmation and ignores a late reply after cancellation', async () => {
    vi.useFakeTimers()
    const {assistant, answer, save, view} = setup()
    assistant.start(true)
    await assistant.turn('What happened?')
    await assistant.turn('Save that')
    expect(save).not.toHaveBeenCalled()
    await assistant.turn('Yes')
    expect(save).toHaveBeenCalledWith(anchor,expect.stringContaining('The lamp guided'),undefined)
    let finish: ((value: {reply:string;evidence:string}) => void) | undefined
    answer.mockImplementationOnce(() => new Promise(resolve => {finish = resolve}))
    const waiting = assistant.turn('One more thing')
    const requestSignal = answer.mock.lastCall![4] as AbortSignal
    assistant.close(false)
    expect(requestSignal.aborted).toBe(true)
    finish!({reply:'Stale response',evidence:sentence})
    await waiting
    expect(view.mock.lastCall?.[0]).toBeUndefined()
  })

  it('expires silent sessions and leaves the reader paused', () => {
    vi.useFakeTimers()
    const {assistant, resume} = setup()
    assistant.start(true)
    vi.advanceTimersByTime(24_001)
    expect(assistant.active()).toBe(false)
    expect(resume).not.toHaveBeenCalled()
  })

  it('keeps quick commands in the reader and recalls past sessions in a book discussion', async () => {
    vi.useFakeTimers()
    const control = vi.fn().mockResolvedValue({message:'350 words per minute.',presentation:true})
    const remember = vi.fn()
    const memory = vi.fn().mockResolvedValue([{title:'The Harbor',chapter:'First chapter',question:'Who was the keeper?',
      reply:'We discussed her role in guiding boats.'}])
    const {assistant,answer} = setup({control,remember,memory})
    assistant.start(true)
    expect(assistant.frame()).toBeUndefined()
    expect(assistant.readerStatus()).toBe('Fern · Listening')
    await assistant.turn('Read at 350 WPM')
    expect(control).toHaveBeenCalledWith({action:'speed',value:'350'},true)
    expect(assistant.frame()).toBeUndefined()
    expect(remember).toHaveBeenCalledWith('Read at 350 WPM','350 words per minute.',anchor.title,anchor.chapter)
    expect(memory).not.toHaveBeenCalled()
    assistant.close(false)
    assistant.start(true)
    await assistant.turn('What did the keeper do?')
    expect(JSON.parse(answer.mock.lastCall![2]).remembered[0].question).toBe('Who was the keeper?')
    expect(assistant.frame()?.word).toBe('Fern')
    assistant.close(false)
  })

  it('browses and pages the gateway conversation history without duplicating turns', async () => {
    vi.useFakeTimers()
    const history = vi.fn().mockResolvedValueOnce({entries:[{question:'Where are the boats?',reply:'At the harbor.'}],cursor:'first'})
      .mockResolvedValueOnce({entries:[],cursor:null})
    const remember = vi.fn()
    const {assistant,view} = setup({gateway:() => ({assistantHistory:history}) as unknown as Gateway,remember})
    assistant.start(true)
    await assistant.turn('What did we talk about boats?')
    expect(view.mock.lastCall?.[0].conversations.entries[0].reply).toBe('At the harbor.')
    await assistant.turn('Older conversations')
    expect(history.mock.lastCall?.slice(0,3)).toEqual(['boats','first',3])
    expect(remember).not.toHaveBeenCalled()
    assistant.close(false)
  })

  it.each(['realtime','gateway'])('grounds a %s voice turn in the open edition before speaking', async source => {
    vi.useFakeTimers()
    const chapter4 = {...anchor,edition:'dune-edition',title:'Dune',chapter:'Chapter 4'}
    const transcript = 'Can you sumarize Chapter 3?'
    const transcribeAssistant = vi.fn().mockResolvedValue(transcript)
    const readingTurn = vi.fn().mockResolvedValue({reply:'The keeper guided the ferry.',evidence:sentence})
    const execute = vi.fn().mockResolvedValue({status:'available',chapterSource:{
      title:'Dune',chapter:'Chapter 3',edition:chapter4.edition,start:0,end:sentence.length,scope:'chapter',text:sentence,
    }})
    const inspect = () => ({revision:'one',screen:'Reader',book:{
      id:chapter4.edition,title:'Dune',chapter:'Chapter 4',index:42,wpm:350,playing:false,
    }})
    const speak = vi.fn().mockResolvedValue(true)
    const {assistant} = setup({snapshot:()=>({anchor:chapter4,source:'The text of Chapter 4.',quiz:{difficulty:'standard'}}),
      gateway:()=>({readingTurn,transcribeAssistant}) as unknown as Gateway,tools:{inspect,execute},speak,
      control:vi.fn(),transcript:async()=>source==='realtime' ? transcript : undefined})
    assistant.start(true)
    await assistant.audio(Uint8Array.from([3,5,0,1]).buffer)
    expect(transcribeAssistant).toHaveBeenCalledTimes(source==='gateway'?1:0)
    expect(execute).toHaveBeenCalledExactlyOnceWith('read_chapter',{book:'dune-edition',chapter:'3',scope:'read-so-far'},expect.any(AbortSignal))
    expect(readingTurn.mock.lastCall?.slice(0,2)).toEqual(['reading-review',sentence])
    expect(speak).toHaveBeenCalledExactlyOnceWith('The keeper guided the ferry.',expect.any(AbortSignal),expect.any(Function),expect.any(AbortSignal))
    expect(assistant.frame()?.design?.scope).toContain('Dune · Chapter 3')
    expect(inspect().book.chapter).toBe('Chapter 4')
    assistant.close(false)
  })

  it('waits for clarification before running a chapter plan in a named book', async () => {
    vi.useFakeTimers()
    const control = vi.fn().mockResolvedValue({message:'Opened Chapter 02.',presentation:true})
      .mockResolvedValueOnce({message:'Which Dune book?',presentation:true,halt:true,clarifyBook:true})
    const {assistant} = setup({control})
    assistant.start(true)
    await assistant.turn('Go to chapter two of Dune')
    expect(control.mock.calls.map(([action]) => action.action)).toEqual(['open-book'])
    await assistant.turn('Dune by Frank Herbert')
    expect(control.mock.calls.slice(1).map(([action]) => action)).toEqual([
      {action:'open-book',value:'Dune by Frank Herbert'},{action:'go-to-chapter',value:'2'},
    ])
    assistant.close(false)
  })

  it.each(['the second one','ring','choose the second one'])('continues the chapter and speed request after %s identifies an edition', async reply => {
    vi.useFakeTimers()
    const candidates = [{id:'novel-1',label:'Dune Messiah by Frank Herbert'},{id:'novel-2',label:'Dune by Frank Herbert'}]
    const control = vi.fn().mockResolvedValue({message:'Done.',presentation:true})
      .mockResolvedValueOnce({message:'Which Dune?',presentation:true,halt:true,clarifyBook:true,candidates})
    const {assistant} = setup({control})
    assistant.start(true)
    await assistant.turn("Let's open Dune to chapter two and set the speed to 350")
    expect(assistant.choosingBook()).toBe(true)
    if (reply === 'ring') await assistant.confirmBook('novel-2')
    else await assistant.turn(reply)
    expect(control.mock.calls.map(c => c[0])).toEqual([
      {action:'open-book',value:'Dune'},{action:'open-edition',value:'novel-2'},
      {action:'go-to-chapter',value:'2'},{action:'speed',value:'350'},
    ])
    expect(assistant.choosingBook()).toBe(false)
    assistant.close(false)
  })

  it('reads an agent draft beside its source and saves to the original passage after navigating', async()=>{
    vi.useFakeTimers()
    let here=anchor
    const readingActions=vi.fn().mockResolvedValue({actions:[{action:'draft-note',value:'Waiting felt like care.'}]})
    const control=vi.fn().mockImplementation(async()=>{here={...anchor,edition:'different',position:90};return {message:'Moved.',presentation:true}})
    const {assistant,save,view}=setup({control,gateway:()=>({readingActions}) as unknown as Gateway,
      snapshot:()=>({source:sentence,anchor:here,quiz:{difficulty:'standard',model:''}})})
    assistant.start(true)
    await assistant.turn('Capture my thought about the keeper')
    await assistant.turn('Compare my draft with the passage')
    expect(view.mock.lastCall?.[0]).toMatchObject({message:'Waiting felt like care.',evidence:sentence,hasDraft:true,presentation:false})
    await assistant.turn('Open my library')
    await assistant.turn('Save my draft')
    expect(save).toHaveBeenCalledExactlyOnceWith(anchor,'Waiting felt like care.',{original:'Waiting felt like care.'})
    assistant.close(false)
  })

  it('keeps the same conversation across R1 holds and passes recent actions to the planner', async () => {
    vi.useFakeTimers()
    const readingActions=vi.fn().mockResolvedValue({actions:[],clarification:'Do you mean the chapter or the whole book?'})
    const {assistant,view}=setup({control:vi.fn().mockResolvedValue({message:'350 words per minute.',presentation:true}),
      gateway:()=>({readingActions}) as unknown as Gateway,screen:()=> 'Reader showing chapter two'})
    assistant.start(true,false,false,true)
    await assistant.turn('Set the speed to 350')
    vi.advanceTimersByTime(25_000)
    expect(assistant.continueDirectCapture()).toBe(true)
    await assistant.turn('Can you take me there instead?')
    const [state] = readingActions.mock.lastCall!
    expect(JSON.parse(state)).toMatchObject({screen:'Reader showing chapter two',recentTurns:[{question:'Set the speed to 350',reply:'350 words per minute.'}]})
    expect(view.mock.lastCall?.[0].message).toBe('Do you mean the chapter or the whole book?')
    assistant.close(false)
  })

  it('verifies a model-selected title when the reader says they are unsure which book', async () => {
    vi.useFakeTimers()
    const readingActions=vi.fn().mockResolvedValue({actions:[{action:'open-book',value:'Dune'},{action:'go-to-chapter',value:'2'}]})
    const control=vi.fn().mockResolvedValue({message:'Which Dune book?',halt:true,clarifyBook:true})
    const {assistant}=setup({control,gateway:()=>({readingActions}) as unknown as Gateway})
    assistant.start(true,false,false,true)
    await assistant.turn('I can’t remember which Dune title, could you open it and take me there?')
    expect(control).toHaveBeenCalledExactlyOnceWith({action:'confirm-book',value:'Dune'},true)
    assistant.close(false)
  })

  it('bounds excerpts and recognizes wake phrases with alternate spellings', () => {
    const complete = 'A'.repeat(4000) + 'B'.repeat(4000) + 'C'.repeat(4000)
    const excerpt = conversationExcerpt(complete,true)
    expect(excerpt.split('\n\n[…]\n\n')).toHaveLength(3)
    expect(excerpt.length).toBeLessThan(10_000)
    expect(removeWakePhrase('Hey, Word Perch. What happened?', ['Wordperch'])).toBe('What happened?')
    expect(removeWakePhrase('Hey Chat, open my library.', ['Jeff'], true)).toBe('open my library.')
    expect(removeWakePhrase('Hey, could you explain the keeper?', ['Wordperch'])).toBe('Hey, could you explain the keeper?')
  })
})

it('lets R1 open the source the model recommended and return to the same answer',async()=>{
  const {assistant,answer,resume}=setup()
  answer.mockResolvedValueOnce({reply:'Seven boats returned.',evidence:'Seven boats came home.',heading:'Returning boats',next:'source'})
  assistant.start(true)
  await assistant.turn('How many boats came home?')
  expect(assistant.frame()?.design?.title).toBe('Returning boats')
  await assistant.cardInput('toggle')
  expect(assistant.frame()?.design?.options?.[0].label).toBe('Read quotation')
  await assistant.cardInput('toggle')
  expect(assistant.frame()?.design?.body).toBe('Seven boats came home.')
  await assistant.cardInput('toggle')
  expect(assistant.frame()?.design?.title).toBe('Returning boats')
  expect(resume).not.toHaveBeenCalled()
  assistant.close(false)
})
