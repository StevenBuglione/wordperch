import {expect,it,vi} from 'vitest'
import {askReaderTools,chapterTarget,directToolRequest,type ReaderToolsExchange,type ReaderToolState} from './reader-tools'
import {matchSpokenBooks} from './shelf'
import {directReaderCommands} from './reader-voice-controls'
import type {CatalogEntry} from './kavita'

it('retains a spoken book, chapter, and pace through a recognizer title error',()=>{
  expect(directReaderCommands('Can you bring me the chapter six of down and set my speed to three hundred fifty')).toHaveLength(3)
  expect(directToolRequest('Can you bring me the chapter six of down and set my speed to three hundred fifty')).toEqual([
    {action:'open-book',value:'down'},{action:'go-to-chapter',value:'6'},{action:'speed',value:'350'},
  ])
  const entry:CatalogEntry={id:'dune',title:'Dune',author:'Frank Herbert',cover:false}
  expect(matchSpokenBooks([{entry}],'down',{spoken:true})).toEqual([{entry}])
  expect(directToolRequest('Go to chapter six and tell me what I missed')).toBeUndefined()
})

it('finds actual numbered content without treating the sixth section as Chapter 6',()=>{
  const contents=[{title:'Preface',startIndex:0},{title:'Chapter 6 · The Arrival',startIndex:10},
    {title:'Chapter six · At Home',startIndex:20}]
  expect(chapterTarget(contents,'6')).toEqual(contents.slice(1))
  expect(chapterTarget(contents,'chapter:20')).toEqual([contents[2]])
  expect(chapterTarget(contents,'2')).toEqual([])
})

it('feeds results back to MCP, deduplicates a retried call and reports the committed result',async()=>{
  let current:ReaderToolState={revision:'r1',screen:'Reader'}
  const calls:ReaderToolsExchange[]=[
    {state:'tool',call:'1',name:'search_library',arguments:{query:'Dune'}},
    {state:'tool',call:'2',name:'open_edition',arguments:{edition_id:'dune',chapter:'6'}},
    {state:'tool',call:'2',name:'open_edition',arguments:{edition_id:'dune',chapter:'6'}},
    {state:'tool',call:'3',name:'set_playback',arguments:{wpm:350}},
    {state:'done',reply:'350, Chapter 9',discussion:false,choiceIds:[]},
  ]
  const server={startReaderTools:vi.fn(async()=>({token:'private'})),
    readerTools:vi.fn(async (_token,_result,_signal)=>calls.shift()!),cancelReaderTools:vi.fn(async()=>{})}
  const execute=vi.fn(async (name:string):Promise<import('./reader-tools').ReaderToolResult>=>{
    if(name==='search_library')return {status:'available',state:current,candidates:[{id:'dune',label:'Dune'}]}
    if(name==='open_edition'){
      current={...current,revision:'r2',book:{id:'dune',title:'Dune',chapter:'Chapter 6',wpm:250,index:10,playing:false}}
      return {status:'applied',message:'Opened Dune to Chapter 6.',state:current}
    }
    current={...current,revision:'r3',book:{...current.book!,wpm:350}}
    return {status:'applied',message:'350 words per minute.',state:current}
  })
  const answer=await askReaderTools(server,{inspect:()=>current,execute},'Open Dune and set 350',undefined,new AbortController().signal)
  expect(execute.mock.calls.map(([name])=>name)).toEqual(['search_library','open_edition','set_playback'])
  expect(server.readerTools.mock.calls[2][1].result.state.book.chapter).toBe('Chapter 6')
  expect(answer.reply).toBe('Opened Dune to Chapter 6. 350 words per minute.')
  expect(answer.confirmed?.state?.book?.wpm).toBe(350)
})

it('does not overwrite a reader change that happens while Jeff is deciding',async()=>{
  let revision='initial'
  const execute=vi.fn()
  const server={startReaderTools:vi.fn(async()=>({token:'private'})),cancelReaderTools:vi.fn(async()=>{}),
    readerTools:vi.fn(async ():Promise<ReaderToolsExchange>=>{
      revision='r1 gesture'
      return {state:'tool',call:'1',name:'set_playback',arguments:{wpm:350}}
    })}
  const answer=await askReaderTools(server,{inspect:()=>({revision,screen:'Reader'}),execute},'Set 350',undefined,new AbortController().signal)
  expect(execute).not.toHaveBeenCalled()
  expect(answer.reply).toContain('The reader changed')
})

it('can route a complete chapter and pace intent through the private MCP fast path',()=>{
  const commands = directToolRequest('Go to chapter two of Dune and set my speed to 350')
  expect(commands?.map(item=>item.action)).toEqual(['open-book','go-to-chapter','speed'])
  expect(directToolRequest('Go to chapter two and set my speed to 350')?.map(item=>item.action)).toEqual(['go-to-chapter','speed'])
})

it('recognizes an abbreviated three-digit pace from the G2 microphone',()=>{
  expect(directToolRequest('Change the words per minute to three seventy five')).toEqual([{action:'speed',value:'375'}])
})
