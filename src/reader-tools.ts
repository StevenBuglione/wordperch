import type {BookChoice, ReaderControlResult, ReaderVoiceAction} from './reading-assistant'
import {chapterNumber, directReaderCommands} from './reader-voice-controls'
import type {Gateway} from './kavita'

export type ReaderIntent = {book?:string;chapter?:string;wpm?:number}
export type ChapterSource = {title:string;chapter:string;edition:string;start:number;end:number;scope:'chapter'|'read-so-far';text:string}
export type ReaderToolState = {
  revision: string
  screen: string
  choices?: {id:string;label:string;focused:boolean}[]
  book?: {id:string;title:string;chapter?:string;index:number;wpm:number;playing:boolean}
  headset?: boolean
  phoneScreen?: string
  glassesScreen?: {kind:string;title:string;page?:number;pages?:number}
  recent?: {question:string;reply:string}[]
}
export type ReaderToolResult = {
  status: 'applied'|'available'|'needs_choice'|'not_found'|'unavailable'|'invalid_arguments'|'stale_state'|'failed'
  state?: ReaderToolState
  message?: string
  quiet?: boolean
  candidates?: BookChoice[]
  edition?: string
  contents?: {id:string;title:string;level:number}[]
  exact?: boolean
  total?:number
  nextCursor?:number
  progress?: {phase:string;received:number;total?:number}
  chapterSource?:ChapterSource
}
export type ReaderToolsExchange =
  | {state:'working'|'cancelled'|'unavailable'}
  | {state:'tool';call:string;name:string;arguments:Record<string,string|number|boolean>}
  | {state:'done';reply:string;discussion:boolean;choiceIds:string[]}
type Server = Pick<Gateway,'startReaderTools'|'readerTools'|'cancelReaderTools'>
export type ReaderTools = {
  inspect:()=>ReaderToolState
  execute:(name:string,args:Record<string,string|number|boolean>,signal:AbortSignal)=>Promise<ReaderToolResult>
}

export async function askReaderTools(server:Server, tools:ReaderTools, text:string, model:string|undefined, signal:AbortSignal, trace?:(name:string,result:ReaderToolResult)=>void,recent?:ReaderToolState['recent'],intent?:ReaderIntent) {
  const initial = tools.inspect()
  const {token} = await server.startReaderTools(text,{...initial,recent},model,signal,intent)
  const cancel = () => {void server.cancelReaderTools(token).catch(() => {})}
  signal.addEventListener('abort',cancel,{once:true})
  let receipt:{call?:string;result?:ReaderToolResult} = {}
  const done = new Map<string,ReaderToolResult>()
  const candidates = new Map<string,BookChoice>()
  let revision = initial.revision
  let confirmed: ReaderToolResult | undefined
  let chapter:ReaderToolResult | undefined
  const applied:string[] = []
  let attemptedChange = false
  try {
    for (;;) {
      signal.throwIfAborted()
      const event = await server.readerTools(token,receipt,signal)
      receipt = {}
      if (event.state === 'working') continue
      if (event.state === 'done') {
        const choices = event.choiceIds.flatMap(id => candidates.get(id) ?? [])
        const reply = confirmed ? confirmed.message || '' : event.reply
        return {reply,discussion:(event.discussion || Boolean(chapter)) && !attemptedChange,confirmed,choices,chapter}
      }
      if (event.state !== 'tool') return {reply:confirmed?.message || (attemptedChange ? 'I couldn’t verify the requested change. Check the reader before trying again.' : ''),
        discussion:false,confirmed,choices:[]}
      const readOnly = ['inspect_reader','search_library','list_library','list_contents','read_chapter','download_status'].includes(event.name)
      let result = done.get(event.call)
      if (!result) {
        if (!readOnly && tools.inspect().revision !== revision) {
          result = {status:'stale_state',message:'The reader changed while I was working. Ask me again from this screen.'}
          return {reply:result.message!,discussion:false,confirmed,choices:[]}
        }
        if (!readOnly) attemptedChange = true
        result = await tools.execute(event.name,event.arguments,signal)
        done.set(event.call,result)
        if (event.name === 'read_chapter') chapter = result
        trace?.(event.name,result)
        if (result.state && (!readOnly || !attemptedChange)) revision = result.state.revision
        for (const item of result.candidates ?? []) candidates.set(item.id,item)
        if (!readOnly && result.status === 'applied') {
          if (result.message) applied.push(result.message)
          confirmed = {...result,message:applied.join(' ')}
        } else if (!readOnly && confirmed && result.message) {
          confirmed = {...confirmed,message:[...applied,result.message].join(' ')}
        }
      }
      receipt = {call:event.call,result}
    }
  } catch (error) {
    if (signal.aborted || !attemptedChange) throw error
    return {reply:confirmed?.message || 'I couldn’t verify the requested change. Check the reader before trying again.',
      discussion:false,confirmed,choices:[]}
  } finally {
    signal.removeEventListener('abort',cancel)
    cancel()
  }
}

export function chapterTarget<T extends {title:string;startIndex:number}>(contents:T[], target:string) {
  const label = target.trim().replace(/^chapter\s+/i,'').trim()
  if (!label) return []
  if (target.startsWith('chapter:')) return contents.filter(c => `chapter:${c.startIndex}` === target)
  const exact = /^\d+$/.test(label)
    ? contents.filter(c => chapterNumber(c.title) === Number(label) || c.title.trim() === label)
    : contents.filter(c => c.title.toLocaleLowerCase() === target.trim().toLocaleLowerCase())
  return exact.length || /^\d+$/.test(label) ? exact :
    contents.filter(c => c.title.toLocaleLowerCase().includes(label.toLocaleLowerCase()))
}

// Fast path only when the whole request belongs to a verified reader workflow.
export function directToolRequest(text:string) {
  const cleaned = text.trim().replace(/[.!?]+$/,'')
  if (/\b(?:actually|instead|but|unless|don't|do not|if|after|before)\b/i.test(cleaned)) return
  const normalized = cleaned.replace(/\b(?:pull up|bring up) (?:chapter|the chapter)\b/i,'open chapter')
  const actions = directReaderCommands(normalized)
  const compound = /\band(?: then)?\s+(?:set|change|adjust)\b/i
  const clauses = normalized.split(compound).map(part=>part.trim())
  if (clauses.length === 2) {
    if (['open-book,go-to-chapter,speed','go-to-chapter,speed'].includes(actions.map(a=>a.action).join()) &&
        /^(?:(?:please|can you|could you|would you|let's) )?(?:open|read|go to|bring me(?: to)?|take me to)\b/i.test(clauses[0]) &&
        /^(?:(?:my|the) )?(?:reading )?(?:speed|pace|wpm|words per minute) to [\d\sa-z-]+$/i.test(clauses[1]) &&
        !/\b(?:and (?![a-z]+$)|then|with|for)\b/i.test(clauses[1])) return actions
    return
  }
  if (/\b(?:and|then|also)\b/i.test(cleaned) && !/\bhundred and\b/i.test(cleaned)) return
  if (actions.length === 2 && actions[0].action === 'open-book' && actions[1].action === 'go-to-chapter' &&
    /^(?:(?:please|can you|could you|would you|let's) )?(?:open|read|go to|bring me(?: to)?|take me to)\b/i.test(cleaned)) return actions
  if (actions.length !== 1) return
  if (actions[0].action === 'speed' && /^(?:(?:please|can you|could you|would you) )?(?:(?:set|change|adjust) (?:my |the )?(?:reading )?(?:speed|pace|wpm|words per minute) to [\d\sa-z-]+|what(?:'s| is) (?:my |the )?(?:current )?(?:reading )?(?:speed|pace|wpm))$/i.test(cleaned)) return actions
  if (actions[0].action === 'open-book' && /^(?:please )?open /i.test(cleaned)) return actions
  if (actions[0].action === 'go-to-chapter' && /^(?:(?:please|can you|could you|would you) )?(?:open|go to|jump to|bring me(?: to)?|take me to) (?:the )?chapter\b/i.test(cleaned)) return actions
}

export function intentForActions(actions:ReaderVoiceAction[]):ReaderIntent|undefined {
  const intent:ReaderIntent = {}
  for (const action of actions) {
    if (action.action === 'open-book') intent.book = action.value
    else if (action.action === 'go-to-chapter') intent.chapter = action.value
    else if (action.action === 'speed' && /^\d{1,4}$/.test(action.value)) intent.wpm = Number(action.value)
    else return
  }
  if (Object.keys(intent).length) return intent
}

export function toolControl(result:ReaderToolResult): ReaderControlResult {
  return {message:result.message || 'Wordperch couldn’t complete that action.',presentation:true,
    halt:result.status !== 'applied' && result.status !== 'available',clarifyBook:result.status === 'needs_choice' && !!result.candidates?.length,
    candidates:result.candidates}
}

export function toolForAction(action:ReaderVoiceAction):{name:string;args:Record<string,string|number|boolean>}|undefined {
  if (action.action === 'go-to-chapter') return {name:'navigate_reader',args:{target:'chapter',value:action.value}}
  if (action.action === 'speed' && /^\d{1,4}$/.test(action.value)) return {name:'set_playback',args:{wpm:Number(action.value)}}
}
