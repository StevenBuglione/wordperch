import type { HeadsetFrame } from './app'
import { GatewayError, type Gateway } from './kavita'
import type { Anchor, NoteEdits, QuizSettings } from './notebook'
import type { ConversationPage, ConversationTurn } from './assistant-memory'
import type { DiagnosticMark } from './diagnostics'
import { choiceIndex } from './headset-selection'
import { quizTextPages as textPages } from './chapter-quiz'
import { chapterNumber, chapterReferences, directReaderCommands, soundsLikeDiscussion } from './reader-voice-controls'
import { askReaderTools, directToolRequest, intentForActions, toolControl, toolForAction, type ChapterSource, type ReaderToolResult, type ReaderTools } from './reader-tools'
import { chapterVisualRequest, type ChapterVisual, type ReadingPacket } from './chapter-companion'

export type ReadingTask = 'reading-ask' | 'reading-review' | 'reading-question' | 'reading-grade'
export type ReadingSection = {label:string; body:string; evidence:string}
export type ReadingReply = {reply: string; evidence: string; heading?:string; sections?:ReadingSection[]; next?:'source'|'follow-up'|'return'}
export type ReaderVoiceAction = {action:string; value:string}
export type BookChoice = {id:string; label:string; title?:string; author?:string}
export type ReaderControlResult = {message:string; presentation?:boolean; halt?:boolean; clarifyBook?:boolean; candidates?:BookChoice[]; clarifySelection?:boolean; quiet?:boolean}
export type AssistantView = {name: string; chapter: string; phase: 'listening' | 'transcribing' | 'thinking' | 'answer' | 'error';
  message: string; evidence?: string; presentation?: boolean; conversations?: ConversationPage;
  heading?:string; sections?:ReadingSection[]; next?:ReadingReply["next"]; bookChoices?:BookChoice[]; hasDraft?:boolean}
type Snapshot = {source: string; anchor: Anchor; quiz: QuizSettings}
type Session = {data: Snapshot; glasses: boolean; direct: boolean; history: {question: string; reply: string}[]; question?: string;
  abort: AbortController; input: AbortController; view: AssistantView; offset: number; reveal: number; revision: number; idle?: ReturnType<typeof setTimeout>;
  animation?: ReturnType<typeof setTimeout>; note?: {edits?:NoteEdits; body:string; anchor:Anchor; confirming:boolean; saving?:boolean}; heard?: boolean; speaking?: boolean; dedicated: boolean;
  audioIssue?: string; micIssue?: string; historyQuery?: string; detectedWake: boolean;
  pendingBookActions?: ReaderVoiceAction[]; bookChoices?: BookChoice[]; pendingSelectionActions?: ReaderVoiceAction[];
  choiceRevision?:string;
  chapterTopic?:ChapterSource; readerAnchor?:Anchor;
  chapterClarification?:string;
  followUpListening?:boolean;
  televisionActive?:boolean; manualPage?:boolean;
  tvLive?: {id:string; owner:string; server:Gateway; version:number; queue:Promise<unknown>; open:boolean; bookId?:string};
  tvThought?: {id:string; body:string; original:string; anchor:Anchor; pending?:boolean};
  tvEvidence?: Anchor;
  waitingForTvNote?: boolean;
  tvGuide?: {token:string; abort:AbortController; server:Gateway}; tvSource?:Anchor;
  card?:'answer'|'source'|'actions'|'section'; sectionIndex?:number; cardSelection?:number; suspended?: boolean}
type Hooks = {
  snapshot: () => Snapshot | undefined
  gateway: () => Gateway | null
  name: () => string
  pause: () => void
  resume: (glasses: boolean) => void
  changed: (view: AssistantView | undefined, glasses: boolean) => void
  save: (anchor: Anchor, text: string, edits?: NoteEdits, queuedId?:string) => Promise<unknown>
  wakeWords: () => string[]
  speak?: (text: string, signal: AbortSignal, progress?:(ratio:number)=>void, connectionSignal?: AbortSignal) => Promise<boolean> | undefined
  liveAudio?: (pcm: Uint8Array, signal: AbortSignal) => void
  transcript?: (signal: AbortSignal) => Promise<string | undefined>
  beginVoice?: (signal: AbortSignal) => void
  muteVoice?: (muted: boolean) => void
  tools?: ReaderTools
  control?: (action: ReaderVoiceAction, glasses: boolean) => Promise<ReaderControlResult>
  chapterVisual?: (request: string, kind: ChapterVisual) => ReadingPacket | string | undefined
  screenKey?: () => string
  screen?: (request: string) => string
  hasChoice?: (text: string) => boolean
  remember?: (question: string, reply: string, title: string, chapter: string) => void
  memory?: (question: string, signal: AbortSignal) => Promise<ConversationTurn[]>
  trace?: DiagnosticMark
}

const excerptGap = '\n\n[…]\n\n'
export function conversationExcerpt(source: string, wholeChapter: boolean) {
  if (!wholeChapter) return source.slice(-7000)
  if (source.length <= 10_000) return source
  const middle = Math.floor(source.length / 2)
  return [source.slice(0, 2800), source.slice(middle - 1400, middle + 1400), source.slice(-4200)].join(excerptGap)
}

const withoutPunctuation = (value: string) => value.toLocaleLowerCase().replace(/[^\p{L}\p{N}\s]/gu, ' ').replace(/\s+/g, ' ').trim()
export function removeWakePhrase(value: string, names: string[], detectedWake = false) {
  const normalized = (s: string) => withoutPunctuation(s).replace(/\s+/g, '')
  const words = value.trim().split(/\s+/)
  const configured = names.map(name => normalized('Hey ' + name))
  for (let count = 1; count <= words.length && count <= 7; count++) {
    if (configured.includes(normalized(words.slice(0, count).join(' ')))) return words.slice(count).join(' ').trim()
  }
  if (detectedWake && names[0] && !/\s/.test(names[0]) && /^(?:hey|hay|hi)$/.test(withoutPunctuation(words[0])) &&
      /^[\p{L}\p{M}]+[,!.?]$/u.test(words[1] ?? '')) return words.slice(2).join(' ').trim()
  return value.trim()
}

export function televisionRequest(text: string, followingUp = false) {
  const utterance = text.trim()
  const display = '(?:T[ .-]*V\\.?|television|big screen)'
  const prefix = utterance.match(new RegExp('^(?:on (?:my |the )?' + display + '|TV mode)[:,.\\s]*(.*)$','i'))
  if (prefix) return prefix[1].trim()
  const suffix = utterance.match(new RegExp('^(.*?)\\s+(?:on|to|onto) (?:my |the )?' + display + '[.!?]*$','i'))
  if (suffix) return suffix[1].trim()
  if (followingUp && /^(?:why|who|what|how|when|explain|tell me|next|previous|go back|pause|show|draw|paint|illustrate|open|(?:generate|create|make|render)\b.{0,55}\b(?:illustration|portrait|image|picture))\b/i.test(utterance)) {
    return utterance
  }
  return undefined
}

function rows(text: string) {
  const output: string[] = []
  for (const paragraph of text.split('\n')) {
    let line = ''
    for (const word of paragraph.split(/\s+/)) {
      if (!word) continue
      if (line && line.length + word.length > 33) { output.push(line); line = '' }
      line += (line ? ' ' : '') + word
    }
    if (line) output.push(line)
  }
  return output
}

export function createReadingAssistant(hooks: Hooks) {
  let current: Session | undefined

  function liveChange(session:Session, change: Record<string,unknown>): Promise<Awaited<ReturnType<Gateway['tvLive']>> | undefined> {
    const live = session.tvLive
    if (!live?.open) return Promise.resolve(undefined)
    const sent = live.queue.catch(() => {}).then(async () => {
      if (!live.open) return
      const args = {id:live.id,owner:live.owner}
      if (['save','undo','discard','draft'].includes(String(change.action))) {
        const confirmed = await live.server.tvLive({...args,action:'status'})
        live.version = confirmed.draftVersion
        live.open = confirmed.open
        if (!live.open) return confirmed
      }
      const result = await live.server.tvLive({...args,version:live.version,...change})
      live.version = result.draftVersion
      live.open = result.open
      return result
    })
    live.queue = sent
    return sent
  }

  function liveStage(session:Session, stage:string, caption?:string, question?:string, source?:string) {
    if (!session.tvLive?.open) return
    void liveChange(session, {action:'stage',turn:session.revision,stage,caption,question,source}).catch(() => {})
  }
  function offline(error: unknown) {
    return error instanceof TypeError || (error instanceof Error && error.name === 'TimeoutError') ||
      (error instanceof GatewayError && [502,503,504].includes(error.status))
  }
  async function saveLiveThought(session:Session) {
    const thought = session.tvThought!
    try {
      if (thought.pending) {
        const {id:draftId,body,original,anchor} = thought
        const draft = await liveChange(session,{action:'draft',draftId,body,original,anchor})
        if (draft?.draft?.id) thought.id = draft.draft.id
        thought.pending = false
      }
      const updated = await liveChange(session,{action:'save'})
      return updated?.draft?.receipt || 'Check the draft on the TV.'
    } catch (error) {
      if (!offline(error)) throw error
      await hooks.save(thought.anchor,thought.body,{structured:true,original:thought.original,bookId:session.tvLive?.bookId},thought.id)
      return 'Saved on iPhone. It will sync to your notebook when you reconnect.'
    }
  }

  function stopGuide(session: Session) {
    const guide = session.tvGuide
    if (!guide) return
    session.tvGuide = undefined
    guide.abort.abort()
    session.speaking = false
    void guide.server.tvGuide(guide.token,{stop:true}).catch(() => {})
  }

  async function playGuide(session: Session, server: Gateway, token: string, revision: number) {
    const abort = new AbortController()
    const {signal} = abort
    session.tvGuide = {token,abort,server}
    let complete: number | undefined
    let deadline = Date.now() + 12_000
    try {
      while (!signal.aborted && current === session && revision === session.revision && Date.now() < deadline) {
        const step = await server.tvGuide(token,{complete},signal)
        if (step.done) break
        if (step.text && step.step !== undefined && step.source && step.quote && step.position !== undefined) {
          const localOffset = step.source.libraryOffsets ? session.data.source.indexOf(step.quote) : -1
          const localStart = Math.max(0,session.data.anchor.position + session.data.anchor.quote.length - session.data.source.length)
          session.tvSource = !step.source.libraryOffsets ? {...step.source,quote:step.quote,position:step.position} :
            localOffset >= 0 ? {...step.source,quote:step.quote,position:localStart+localOffset} : undefined
          session.view = {...session.view,chapter:step.source.chapter}
          session.speaking = true
          setView(session,'answer',step.text,step.quote,true)
          clearTimeout(session.idle)
          const monitor = setInterval(() => {
            void server.tvGuide(token,{playing:step.step},signal).then(status => {
              if (status.done) abort.abort()
            }).catch(() => {})
          },500)
          const spoken = await Promise.resolve(hooks.speak?.(step.text,signal,undefined,session.abort.signal)).finally(() => clearInterval(monitor))
          session.speaking = false
          if (signal.aborted) return
          if (!spoken) {
            setView(session,'answer','Use the TV remote to step through the recap.',undefined,true)
            break
          }
          complete = step.step
          deadline = Date.now() + 12_000
        } else {
          await new Promise<void>(resolve => setTimeout(resolve, 320))
        }
      }
    } catch (error) {
      if (!signal.aborted) throw error
    } finally {
      if (session.tvGuide?.abort === abort) {
        stopGuide(session)
        armIdle(session)
        show(session)
      }
    }
  }

  function show(session: Session) {
    if (current === session) hooks.changed({...session.view,bookChoices:session.bookChoices,hasDraft:Boolean(session.note)}, session.glasses)
  }
  function armIdle(session: Session) {
    clearTimeout(session.idle)
    if (session.glasses && !session.suspended && !session.speaking) session.idle = setTimeout(() => close(false), session.direct ? 90_000 : 24_000)
  }
  function setView(session: Session, phase: AssistantView['phase'], message: string, evidence?: string, presentation = false) {
    clearTimeout(session.animation)
    clearTimeout(session.idle)
    session.view = {...session.view, phase, message, evidence, heading:undefined, sections:undefined, next:undefined, conversations:undefined, presentation: presentation || !session.dedicated}
    if (phase === 'listening' || phase === 'thinking' || phase === 'transcribing')
      liveStage(session,phase === 'transcribing' ? 'thinking' : phase,message)
    hooks.trace?.('assistant.phase',{phase,mode:session.view.presentation ? 'hud' : 'conversation'})
    session.offset = 0
    session.card = undefined
    session.cardSelection = 0
    session.heard = false
    session.reveal = session.glasses && phase === 'answer' && !session.view.presentation ? 1 : Infinity
    if (session.reveal === 1) {
      const total = Math.min(4, rows(message).length)
      const nextLine = () => {
        if (current !== session || session.reveal >= total) return
        session.reveal++
        show(session)
        if (session.reveal < total) session.animation = setTimeout(nextLine, 130)
      }
      session.animation = setTimeout(nextLine, 130)
    }
    if (phase === 'listening' || phase === 'answer' || phase === 'error') armIdle(session)
    show(session)
  }
  function close(resume: boolean) {
    const session = current
    if (!session) return
    current = undefined
    clearTimeout(session.idle)
    clearTimeout(session.animation)
    void liveChange(session,{action:'dismiss'}).catch(() => {})
    session.abort.abort()
    stopGuide(session)
    session.input.abort()
    if (session.suspended) hooks.muteVoice?.(false)
    hooks.trace?.('assistant.closed',{playing:resume})
    if (resume) hooks.resume(session.glasses)
    hooks.changed(undefined, session.glasses)
  }
  function interruptReply() {
    const session = current
    if (!session?.glasses || !session.tvLive?.open || !session.speaking) return false
    session.revision++
    stopGuide(session)
    session.input.abort()
    session.input = new AbortController()
    session.speaking = false
    session.audioIssue = undefined
    setView(session,'listening','I’m listening.')
    hooks.trace?.('assistant.interrupted',{source:'ring'})
    return true
  }
  function fail(session: Session, error: unknown) {
    if (current !== session) return
    hooks.trace?.('assistant.failed',{code:error instanceof Error ? error.name : 'unknown',
      status:typeof error === 'object' && error && 'status' in error ? Number(error.status) : undefined})
    setView(session, 'error', error instanceof Error ? error.message : 'Couldn’t reach your reading assistant.')
    liveStage(session,'answer',session.view.message)
  }

  async function replyTo(session: Session, revision: number, question: string, reply: string, evidence?: string, presentation = false, quiet = false,
      about:Pick<Anchor,'title'|'chapter'> = session.data.anchor) {
    const {title,chapter} = about
    hooks.remember?.(question,reply,title,chapter)
    session.history = [...session.history,{question,reply}].slice(-4)
    hooks.trace?.('assistant.reply',{length:reply.length})
    session.manualPage = false
    let lastSpeechProgress = 0
    let reportedPlayback = false
    liveStage(session,'answer',reply,question,evidence || '')
    const speech = quiet ? undefined : hooks.speak?.(reply,session.input.signal,ratio=>{
      if (!reportedPlayback && current === session && revision === session.revision) {
        reportedPlayback = true
        liveStage(session,'speaking',reply)
      }
      if (current!==session || revision!==session.revision || session.card!=='answer' || session.manualPage || ratio<lastSpeechProgress) return
      lastSpeechProgress = ratio
      const pages = textPages(reply)
      const weights = pages.map(page=>page.length)
      let remaining = Math.min(.999,Math.max(0,ratio))*weights.reduce((total,count)=>total+count,0)
      let page = 0
      while (page+1<weights.length && remaining>=weights[page]) remaining -= weights[page++]
      if (session.offset!==page) {session.offset=page;show(session)}
    },session.abort.signal)
    session.speaking = Boolean(speech)
    session.audioIssue = undefined
    session.view = {...session.view,chapter}
    setView(session, 'answer', reply, evidence, presentation)
    if (!session.view.presentation && !session.card) {session.card='answer';show(session)}
    if (!speech) { liveStage(session,'audio-unavailable',reply); return }
    clearTimeout(session.idle)
    const spoken = await speech
    if (current !== session || revision !== session.revision) return
    session.speaking = false
    session.audioIssue = spoken ? undefined : 'GPT audio unavailable'
    liveStage(session,spoken ? 'answer' : 'audio-unavailable',reply)
    hooks.trace?.('assistant.audio-reply',{accepted:spoken})
    armIdle(session)
    show(session)
  }

  async function showConversations(session: Session, query: string, older: boolean) {
    const server = hooks.gateway()
    if (!server) throw new Error('Connect your Wordperch gateway to see past conversations.')
    const before = older ? session.view.conversations?.cursor ?? undefined : undefined
    if (older && !before) return
    const revision = ++session.revision
    session.dedicated = true
    session.historyQuery = query
    setView(session,'thinking','Looking up your conversations')
    const page = await server.assistantHistory(query,before,session.glasses ? 3 : 12,session.input.signal)
    if (current !== session || revision !== session.revision) return
    const message = page.entries.length ? (query ? `Conversations about ${query}` : 'Conversation history') : 'No matching conversations.'
    setView(session,'answer',message)
    session.view.conversations = page
    if (session.glasses) session.reveal = Infinity
    show(session)
  }

  function viewRows(view: AssistantView) {
    const text = rows(view.message)
    if (view.evidence) text.push(...rows('“' + view.evidence + '”'))
    for (const entry of view.conversations?.entries ?? []) {
      text.push('',...rows(entry.title ? `${entry.title} · ${entry.chapter}` : ''),...rows(entry.question),...rows(entry.reply))
    }
    if (view.conversations?.cursor) text.push('Say “Older conversations”')
    return text
  }

  async function turn(text: string, session = current, selectedEdition?: string, fromChapterMenu = false) {
    if (!session || session !== current) return
    const signal = session.input.signal
    text = text.trim().slice(0, 1000)
    hooks.trace?.('assistant.utterance',{length:text.length})
    if (!text) {
      setView(session, 'listening', 'Go ahead. What would you like to discuss?')
      return
    }
    const clarified = text.match(/^(?:just |please )?(review|recap|summari[sz]e|go to|open)(?: (?:it|that(?: chapter)?))?[.?!]*$/i)
    if (session.chapterClarification && clarified) text = `${clarified[1]} chapter ${session.chapterClarification}`
    session.chapterClarification = undefined
    const command = withoutPunctuation(text)
    if (session.tvGuide) stopGuide(session)
    const snapshot = hooks.snapshot()
    if (snapshot) {
      if (session.readerAnchor && (session.readerAnchor.edition !== snapshot.anchor.edition || session.readerAnchor.chapter !== snapshot.anchor.chapter)) {
        session.chapterTopic = undefined
        session.question = undefined
      }
      session.readerAnchor = snapshot.anchor
      session.data = snapshot
    }
    if(session.view.phase==='answer' && session.view.evidence && /^(?:show|read|open) (?:the |that )?(?:quotation|source|evidence|supporting passage)$/.test(command)){
      session.dedicated=true;session.view.presentation=false;session.card='source';session.offset=0;show(session);armIdle(session);return
    }
    if(session.card && /^(?:back|back to (?:the )?answer)$/.test(command)){
      session.card='answer';session.offset=0;show(session);armIdle(session);return
    }
    if (/^(please )?(keep reading|resume (reading|the book)|back to (reading|the book)|continue reading)( please)?$/.test(command)) return close(true)
    if (/^(stop listening|end conversation|cancel|never mind)$/.test(command)) return close(false)
    try {
      const recall = command.match(/^(?:(?:show|open|browse) (?:my |the )?(?:conversation|chat) history|conversation history|what did we (?:talk|discuss)(?: about)?|(?:search|find) (?:my |the )?(?:conversation|chat) history)(?: (?:for |about )?(.+))?$/)
      if (recall || command === 'older conversations') {
        await showConversations(session,recall ? recall[1] ?? '' : session.historyQuery ?? '',!recall)
        return
      }
      if (/^(?:please )?remember (?:that |this |i |my )/.test(command) && hooks.remember && hooks.gateway()) {
        await replyTo(session,++session.revision,text,'I’ll remember that.')
        return
      }
      const server = hooks.gateway()
      const tvText = session.glasses ? televisionRequest(text) : undefined
      const liveText = tvText ?? text
      const startLive = session.glasses && /\b(?:talk (?:it |this )?through|talk through this|live conversation|help me (?:make|write|turn).{0,35}(?:a )?note)\b/i.test(liveText)
        && (tvText !== undefined || /\b(?:note|TV|television)\b/i.test(liveText))
      if (startLive && !session.tvLive?.open && session.data.anchor.edition) {
        if (!server || typeof server.tvLive !== 'function') return replyTo(session,++session.revision,text,'Connect to your Wordperch gateway to start a TV conversation.')
        const id = crypto.randomUUID(), owner = crypto.randomUUID()
        const anchor = {...session.data.anchor}
        const result = await server.tvLive({action:'open',id,owner,anchor,name:hooks.name()},signal)
        if (current !== session || signal.aborted) {
          void server.tvLive({action:'dismiss',id,owner}).catch(() => {})
          return
        }
        session.tvLive = {id,owner,server,version:result.draftVersion,queue:Promise.resolve(),open:result.open,bookId:result.bookId}
        if (!/\b(?:chapter [0-9]|why|how)\b/i.test(liveText) || /\bnote\b/i.test(liveText)) {
          session.waitingForTvNote = /\bnote\b/i.test(liveText)
          return replyTo(session,++session.revision,text,session.waitingForTvNote ? 'What would you like the note to say?' : 'I’m here. What would you like to talk through?')
        }
        text = liveText
      }
      const liveCommand = withoutPunctuation(liveText)
      if (session.tvLive?.open) {
        if (/^(?:save (?:it|that|this|the draft|the note|my note)(?: to my notebook| as a note)?|yes save it|undo(?: that| save)?|discard (?:the |my )?draft)$/.test(liveCommand) && session.tvThought) {
          const action = liveCommand.startsWith('undo') ? 'undo' : liveCommand.startsWith('discard') ? 'discard' : 'save'
          const revision = ++session.revision
          if (action === 'save') {
            const receipt = await saveLiveThought(session)
            if (current === session && revision === session.revision) return replyTo(session,revision,text,receipt)
            return
          }
          const updated = await liveChange(session,{action})
          if (current !== session || revision !== session.revision) return
          if (action === 'discard') session.tvThought = undefined
          else if (updated?.draft?.id) session.tvThought.id = updated.draft.id
          return replyTo(session,revision,text,updated?.draft?.receipt || (action === 'discard' ? 'Discarded the draft.' : 'Check the draft on the TV.'))
        }
        const dictated = liveText.match(/^(?:please )?(take a note|save (?:this|my) (?:thought|note|idea|theory)|(?:make|draft|write) (?:a |the )?note|note that|my thought is|write down)\s*(?:[:,]\s*|\bthat\s+)?(.+)$/i)
        const edit = session.tvThought && /^(?:shorten|rewrite|revise|clarify|change|make (?:it|the note)|add (?:to )?(?:the note|that)|that was my theory)\b/i.test(liveText)
        const spontaneousNote = session.waitingForTvNote && !dictated && !edit
        if (dictated || edit || spontaneousNote) {
          session.waitingForTvNote = false
          const revision = ++session.revision
          const previous = session.tvThought
          const anchor = previous && edit ? previous.anchor : session.tvEvidence ?? session.data.anchor
          const original = previous && edit ? previous.original : (dictated?.[2] || liveText).trim()
          const instruction = previous && edit
            ? 'Apply this requested edit while keeping the reader’s meaning: '+liveText+'\n\nExisting draft: '+previous.body
            : original
          setView(session,'thinking',edit ? 'Revising your draft' : 'Drafting your note')
          const polished = await server?.polishNote(anchor.quote,instruction,session.data.quiz.model,signal).catch(() => undefined)
          if (current !== session || revision !== session.revision || signal.aborted) return
          if (edit && !polished?.body) return replyTo(session,revision,text,'I couldn’t revise it yet. Your draft is still here.')
          const body = polished?.body || original
          const draftId = previous && edit ? previous.id : crypto.randomUUID()
          session.tvThought = {id:draftId,body,original,anchor,pending:true}
          const explicit = dictated && /^(?:take|save|write down|note that)/i.test(dictated[1])
          try {
            const draft = await liveChange(session,{action:'draft',body,original,anchor,draftId})
            if (draft?.draft?.id && draft.draft.state === 'draft') session.tvThought.id = draft.draft.id
            session.tvThought.pending = false
          } catch (error) {
            if (!offline(error)) throw error
            if (!explicit) return replyTo(session,revision,text,'The TV is unreachable. Your draft is still here. Say “save it” to keep it on your iPhone.')
          }
          if (explicit) {
            const receipt = await saveLiveThought(session)
            return replyTo(session,revision,text,receipt)
          }
          return replyTo(session,revision,text, edit ? 'I updated the draft. Say “save it” when it’s ready.' : 'Your draft is on the TV. You can revise it or say “save it.”')
        }
        if (tvText !== undefined && !/\b(?:image|portrait|picture|tree|recap|walkthrough|map|quiz|open|show my (?:notes|notebook|boards))\b/i.test(liveText))
          text = liveText
        liveStage(session,'thinking','Checking your request')
      }
      if (session.note) {
        const draft = session.note
        if (/^(discard (?:my |the )?(?:draft|note)|no don.t save it)$/.test(command)) {
          session.note = undefined
          return replyTo(session,++session.revision,text,'Discarded the draft.')
        }
        if (/^(?:read|show|compare) (?:me )?(?:my |the )?(?:draft|note)(?: (?:with|and|against) (?:its |the )?(?:source|passage))?$/.test(command)) {
          draft.confirming = true
          if (!session.dedicated) hooks.pause()
          session.dedicated = true
          return replyTo(session,++session.revision,text,draft.body,draft.anchor.quote)
        }
        const approve = /^(save (?:my|the) draft|save (?:my|the) drafted note)$/.test(command) ||
          draft.confirming && /^(yes|save|save it|confirm|yes save it)$/.test(command)
        if (approve) {
          if (draft.saving) return
          draft.saving = true
          const revision = ++session.revision
          setView(session, 'thinking', 'Saving to your notebook')
          try {
            await hooks.save(draft.anchor,draft.body,draft.edits)
            if (session.note === draft) session.note = undefined
            if (current === session && revision === session.revision) await replyTo(session,revision,text,'Saved to your notebook.')
          } finally { draft.saving = false }
          return
        }
        draft.confirming = false
      }
      const capture = text.match(/^(?:please )?(?:save|note|write down) (?:this|my) (?:thought|idea|theory)(?:\s*[:,]\s*|\s+that\s+)(.+)$/i)
      if (capture) {
        const anchor = session.tvSource ?? session.data.anchor
        const revision = ++session.revision
        setView(session,'thinking','Saving your thought')
        await hooks.save(anchor,capture[1],{original:capture[1],structured:true})
        if (current === session && session.revision === revision)
          await replyTo(session,revision,text,`Saved on iPhone under ${anchor.title}, ${anchor.chapter}.`,undefined,true)
        return
      }
      if (/^(save (that|this)( (to my notebook|with this passage))?|save (a|this|that) note|make a note|save what we just worked out)$/.test(command)) {
        const latest = session.history.at(-1)
        if (!latest && !session.tvSource) return setView(session, 'listening', 'Ask about the book first, then say “Save that.”')
        const topic = session.chapterTopic
        const anchor = session.tvSource ?? (topic ? {...session.data.anchor,edition:topic.edition,title:topic.title,chapter:topic.chapter,
          position:topic.start,quote:session.view.evidence || topic.text.slice(0,400)} : session.data.anchor)
        session.note = {body:session.tvSource ? session.view.message : latest!.question + '\n\n' + latest!.reply,anchor:{...anchor},
          edits:session.tvSource ? {structured:true} : undefined,confirming:true}
        return replyTo(session,++session.revision,text,'Save the last question and answer with this passage? Say “Yes” to save.',undefined,false,false,anchor)
      }

      if (/^(?:(?:hey|hi|hello|are you there|are you still there|are you still here|are you listening|are you still here listening|can you hear me)(?: jeff)?)$/.test(command)) {
        await replyTo(session,++session.revision,text,'I’m here.',undefined,true)
        return
      }
      const television = session.glasses || fromChapterMenu ? televisionRequest(text, session.televisionActive && !session.tvLive?.open) : undefined
      if (television !== undefined) {
        const revision = ++session.revision
        session.televisionActive = true
        if (!television) return replyTo(session,revision,text,'What would you like me to show on the TV?')
        if (!server) return replyTo(session,revision,text,'Connect to your Wordperch gateway to control the TV.')
        setView(session,'thinking','Working on the TV request')
        hooks.beginVoice?.(session.abort.signal)
        const visual = chapterVisualRequest(television)
        const reading = visual && hooks.chapterVisual?.(television,visual)
        if (typeof reading === 'string') return replyTo(session,revision,text,reading)
        if (visual && reading) {
          const result = await server.presentChapter(television,visual,reading,signal)
          if (current !== session || revision !== session.revision || signal.aborted) return
          if (result.guide) {
            session.tvSource = undefined
            return await playGuide(session,server,result.guide,revision)
          }
          return await replyTo(session,revision,text,result.reply)
        }
        const result = await server.presentOnTv(television,session.data.anchor.title ?? '',signal)
        if (current === session && revision === session.revision && !signal.aborted) {
          await replyTo(session,revision,text,result.reply || 'It’s on the TV.')
        }
        return
      }
      session.televisionActive = false
      let local = hooks.control ? directReaderCommands(text) : []
      const typed = hooks.tools
      let localFallback = false
      let needsEvidence = false
      let pending = Boolean(session.pendingBookActions || session.pendingSelectionActions)
      if (typed && session.choiceRevision && session.choiceRevision !== typed.inspect().revision) {
        session.pendingBookActions = undefined
        session.pendingSelectionActions = undefined
        session.bookChoices = undefined
        session.choiceRevision = undefined
        if (selectedEdition || /^(?:yes|that one|the (?:first|second|third) one|first|second|third)$/.test(command)) {
          await replyTo(session,++session.revision,text,'The reader moved. Which book did you want?',undefined,true)
          return
        }
        pending = false
      }
      if (typed && /^(?:(?:what(?:s| is)|with|whats) (?:my |the )?(?:current )?(?:reading speed|reading pace|speed|pace|wpm|words per minute)|how fast am i reading)$/.test(command)) {
        const book = typed.inspect().book
        if (book) {
          await replyTo(session,++session.revision,text,`${book.wpm} words per minute.`,undefined,true)
          return
        }
      }
      const discussionText = command.replace(/^(?:(?:ok|okay|please|hey|can you|could you|would you|will you) )+/,'')
      const chapterReview = /\b(review|recap|summ?ari[sz]e|summ?ary|synopsis|go over|catch me up)\b/.test(discussionText)
      const references = chapterReferences(text)
      const readingDiscussion = chapterReview || /^(?:why|who|where|when|how (?:did|does|was|were|is)|explain|compare|contrast|define|unpack|what (?:happens|happened|does|did|is the meaning)|walk me through|tell me (?:about|more)|quiz)\b/.test(discussionText) ||
        Boolean(session.question)
      const chapterQuestion = readingDiscussion && references.length > 0
      const discussingTopic = Boolean(session.chapterTopic && !local.length &&
        /^(?:what|why|who|where|when|how|and|so|anything|any other|is there|was there|did|tell me|explain)\b/.test(discussionText))
      if (chapterQuestion) local = []
      if (!readingDiscussion && !local.length && references.length===1 && /^\d+$/.test(references[0].chapter) && session.data.anchor.edition &&
          !/\b(?:switch|open|go|jump|skip|read|start|bring|move|take|find|show|put|return|want)\b/.test(discussionText)) {
        const {chapter} = references[0]
        session.chapterClarification = chapter
        await replyTo(session,++session.revision,text,`Did you want a summary of Chapter ${chapter} of ${session.data.anchor.title}, or should I go there?`,undefined,true)
        return
      }
      let resolved:ReaderToolResult | undefined
      const fast = typed && directToolRequest(text)
      const intent = fast && intentForActions(fast)
      const modelAvailable = Boolean(server && typeof server.startReaderTools === 'function')
      if (typed && server && modelAvailable && !pending && !readingDiscussion && !discussingTopic && (!fast || intent)) {
        const revision = ++session.revision
        session.dedicated = false
        setView(session,'thinking','Working on that')
        const started = performance.now()
        hooks.trace?.('assistant.route',{source:'mcp'})
        const answer = await askReaderTools(server,typed,text,session.data.quiz.model,signal,(name,result) =>
          hooks.trace?.('assistant.tool-result',{action:name,status:result.status,accepted:result.status==='applied'}),session.history.slice(-3).map(({question,reply})=>({question:question.slice(0,400),reply:reply.slice(0,600)})),intent || undefined).catch(error => {
            if (signal.aborted) throw error
            return undefined
          })
        if (current !== session || revision !== session.revision || signal.aborted) return
        hooks.trace?.('assistant.tool-turn',{duration:Math.round(performance.now()-started),accepted:Boolean(answer?.confirmed)})
        if (answer && (answer.reply || answer.confirmed) && !answer.discussion) {
          if (answer.choices.length) {
            session.bookChoices = answer.choices
            session.pendingBookActions = local.filter(a => a.action === 'go-to-chapter' || a.action === 'speed')
            session.choiceRevision = typed.inspect().revision
          }
          session.data = hooks.snapshot() ?? session.data
          await replyTo(session,revision,text,answer.reply || answer.confirmed!.message!,undefined,true,answer.confirmed?.quiet)
          return
        }
        if (answer?.discussion) { local = []; needsEvidence = true; resolved = answer.chapter }
        else {
          local = fast || []
          localFallback = true
        }
      } else if (typed && !pending && !readingDiscussion && fast) {
        local = fast
      }
      const followUp = session.pendingBookActions
      if (typed && followUp && session.bookChoices?.length) {
        const candidates = session.bookChoices
        const index = selectedEdition ? candidates.findIndex(c=>c.id===selectedEdition) :
          candidates.length === 1 && /^(yes|that one|correct|exactly)$/.test(command) ? 0 :
          choiceIndex(candidates.map(c=>c.label),text.replace(/^(?:the one (?:called|named)|i meant|i mean)\s+/i,''))
        if (index !== undefined && index >= 0) {
          local = [{action:'open-edition',value:candidates[index].id},...followUp]
          session.bookChoices = undefined
          session.pendingBookActions = undefined
          session.choiceRevision = undefined
        } else if (/^(?:which|what are|show|repeat) (?:ones|books|choices|options)/.test(command)) {
          await replyTo(session,++session.revision,text,candidates.map(c=>c.label).join(', '),undefined,true)
          return
        } else if (!local.length && !readingDiscussion) {
          await replyTo(session,++session.revision,text,candidates.length===1 ? `Did you mean ${candidates[0].label}?` :
            `Which book did you mean? ${candidates.map(c=>c.label).join(', ')}.`,undefined,true)
          return
        }
      }
      if (session.pendingBookActions) {
        const candidates = session.bookChoices || []
        const name = local[0]?.action === 'headset-select' ? local[0].value : text.replace(/^(?:the one (?:called|named)|i meant|i mean)\s+/i,'')
        const index = selectedEdition ? candidates.findIndex(c => c.id === selectedEdition) : candidates.length === 1 && /^(yes|that one|correct|exactly)$/.test(command) ? 0 :
          name.trim() ? choiceIndex(candidates.map(c => c.label),name) : undefined
        if ((!local.length || local[0].action === 'headset-select') && index !== undefined && index >= 0)
          local = [{action:'open-edition',value:candidates[index].id},...session.pendingBookActions]
        else if (!local.length && !soundsLikeDiscussion(text))
          local = [{action:'open-book',value:name},...session.pendingBookActions]
        else if (local[0]?.action === 'open-book' && local.length === 1)
          local.push(...session.pendingBookActions)
        session.bookChoices = undefined
        session.pendingBookActions = undefined
      }
      if (session.pendingSelectionActions) {
        if (!local.length && !soundsLikeDiscussion(text)) local = [{action:'headset-select',value:text}]
        if (local[0]?.action === 'headset-select') local.push(...session.pendingSelectionActions)
        session.pendingSelectionActions = undefined
      }
      if (!local.length && !readingDiscussion && !discussingTopic && session.glasses && hooks.hasChoice?.(text)) local = [{action:'headset-select',value:text}]
      const quiz = !local.length && /\b(quiz me|ask (me )?(a |another )?(hard(er)? |easy |easier )?question|another (hard(er)? )?question)\b/.test(command)
      const review = !local.length && chapterReview
      const revision = ++session.revision
      if (hooks.control && !needsEvidence && !quiz && !review && (local.length || (!readingDiscussion && !discussingTopic && !session.question && !soundsLikeDiscussion(text)))) {
        setView(session,'thinking','Understanding your request')
        const plannedScreen = hooks.screenKey?.()
        let state = hooks.screen?.(text) ?? 'Wordperch reader'
        if (!local.length) {
          const recall = /\b(last time|usual|used before|same as before|remember)\b/.test(command)
          const pastTurns = recall ? (await hooks.memory?.(text,signal) ?? []).map(({question,reply}) => ({question,reply})) : undefined
          state = JSON.stringify({screen:state,recentTurns:session.history.slice(-4).map(({question,reply}) => ({question:question.slice(0,250),reply:reply.slice(0,500)})),pastTurns})
        }
        const plan = local.length || !server || localFallback ? {actions:local} : await server.readingActions(state,text,session.data.quiz.model,signal)
        // Preserve the rest of the request while the reader identifies a book they are unsure about.
        const uncertainBook = /\b(?:not sure|do(?:n['’]t| not) (?:know|remember)|can(?:['’]t|not) remember|which (?:book|title|edition|one))\b/i.test(text)
        const actions = uncertainBook ? plan.actions.map(action => action.action === 'open-book' ? {...action,action:'confirm-book'} : action) : plan.actions
        const {clarification} = plan
        hooks.trace?.('assistant.route',{source:local.length ? 'local' : 'model',count:actions.length,actions:actions.map(item => item.action).join(',')})
        if (current !== session || revision !== session.revision) return
        if (!local.length && actions.length && plannedScreen !== hooks.screenKey?.()) {
          await replyTo(session,revision,text,'The screen changed while I was looking. Which item do you want now?')
          return
        }
        if (!actions.length && clarification) {
          await replyTo(session,revision,text,clarification,undefined,true)
          return
        }
        if (!actions.length && uncertainBook && /\b(?:books?|titles?|edition|novel)\b/i.test(text)) {
          await replyTo(session,revision,text,'Which book should I open? You can say the title or author.',undefined,true)
          return
        }
        if (actions.length) {
          session.dedicated = false
          const messages: string[] = []
          let presentation = false
          let quiet = false
          for (const [index,action] of actions.entries()) {
            if (current !== session || revision !== session.revision) return
            if (action.action === 'draft-note') {
              if (session.data.anchor.edition && action.value) {
                const anchor = {...session.data.anchor}
                const edited = server?.polishNote ? await server.polishNote(anchor.quote,action.value,session.data.quiz.model,signal).catch(()=>undefined) : undefined
                if (current !== session || revision !== session.revision) return
                const body = edited?.body || action.value
                const edits:NoteEdits = {original:action.value}
                if (edited?.suggestion && edited.citation && anchor.quote.includes(edited.citation))
                  Object.assign(edits,{suggestedFrom:body,suggestion:edited.suggestion,citation:edited.citation})
                session.note = {body,edits,anchor,confirming:true}
                messages.push('Save this note with the passage? Say yes to save it.')
              } else messages.push('Open a passage before saving a note.')
              break
            }
            hooks.trace?.('assistant.action',{action:action.action})
            let result:ReaderControlResult
            const compoundChapter = typed && ['open-book','open-edition','confirm-book'].includes(action.action)
              && actions[index+1]?.action === 'go-to-chapter' ? actions[index+1].value : undefined
            if (compoundChapter && typed && action.action === 'open-edition') {
              result = toolControl(await typed.execute('open_edition',{edition_id:action.value,chapter:compoundChapter},signal))
            } else if (typed && ['open-book','open-edition','confirm-book'].includes(action.action)) {
              if (action.action === 'open-edition') {
                result = toolControl(await typed.execute('open_edition',{edition_id:action.value},signal))
              } else {
                const found = await typed.execute('search_library',{query:action.value},signal)
                const choices = found.candidates ?? []
                if (found.exact && action.action === 'open-book') {
                  result = toolControl(await typed.execute('open_edition',{edition_id:choices[0].id,...(compoundChapter ? {chapter:compoundChapter} : {})},signal))
                } else if (choices.length) {
                  const offered = choices.slice(0,3)
                  const message = offered.length === 1 ? `Did you mean ${offered[0].label}?` :
                    `Which book did you mean? ${offered.map(c=>c.label).join(', ')}.`
                  result = {message,presentation:true,halt:true,clarifyBook:true,candidates:offered}
                } else result = {message:`I couldn’t find “${action.value}” in your library. Try the author or full title.`,presentation:true,halt:true}
              }
            } else if (typed) {
              if (action.action === 'go-to-chapter' && ['open-book','open-edition','confirm-book'].includes(actions[index-1]?.action)) continue
              const tool = toolForAction(action)
              result = tool ? toolControl(await typed.execute(tool.name,tool.args,signal)) : await hooks.control(action,session.glasses)
            } else result = await hooks.control(action,session.glasses)
            hooks.trace?.('assistant.action-finished',{action:action.action,accepted:!result.halt})
            messages.push(result.message)
            presentation = Boolean(result.presentation)
            quiet = Boolean(result.quiet)
            const updated = hooks.snapshot()
            if (updated) session.data = updated
            if (result.clarifyBook) {
              session.pendingBookActions = actions.slice(index + 1)
              session.bookChoices = result.candidates
              session.choiceRevision = typed?.inspect().revision
            }
            if (result.clarifySelection) session.pendingSelectionActions = actions.slice(index + 1)
            if (result.halt) break
          }
          if (current !== session || revision !== session.revision) return
          const updated = hooks.snapshot()
          if (updated) {
            session.data = updated
            if (session.readerAnchor?.edition !== updated.anchor.edition || session.readerAnchor?.chapter !== updated.anchor.chapter) session.chapterTopic = undefined
            session.readerAnchor = updated.anchor
          }
          await replyTo(session,revision,text,messages.join(' '),undefined,presentation && session.glasses,quiet)
          if (!session.glasses && presentation && !session.pendingBookActions && current === session && revision === session.revision) close(false)
          return
        }
      }
      if (hooks.control && !needsEvidence && !session.dedicated && !quiz && !review && !readingDiscussion && !discussingTopic && !soundsLikeDiscussion(text) && !session.question) {
        await replyTo(session,revision,text,localFallback ? 'I couldn’t reach Jeff’s reader controls. Try again, or use the ring to keep reading.' : 'Which part of Wordperch should I open or change?')
        return
      }
      if (!server) throw new Error('Connect a Wordperch gateway to discuss this book.')
      if (!session.dedicated) {
        hooks.pause()
        const nowReading = hooks.snapshot()
        if (nowReading) session.data = nowReading
      }
      session.dedicated = true
      const task: ReadingTask = quiz ? 'reading-question' : review ? 'reading-review' : session.question ? 'reading-grade' : 'reading-ask'
      hooks.trace?.('assistant.route',{action:task})
      if (quiz || review) session.question = undefined
      if (quiz && /\b(hard|harder)\b/.test(command)) session.data.quiz = {...session.data.quiz, difficulty:'hard'}
      if (quiz && /\b(easy|easier)\b/.test(command)) session.data.quiz = {...session.data.quiz, difficulty:'easy'}
      if (references.length > 1 && readingDiscussion) {
        await replyTo(session,revision,text,'Which chapter should we start with?')
        return
      }
      const reference = chapterQuestion ? references[0] : undefined
      if (reference && typed && (reference.chapter !== 'current' || !session.data.anchor.edition || !session.data.anchor.quote || review)) {
        const full = /\b(?:full|whole|entire) chapter\b|\b(?:include|okay with|fine with|don.t mind) spoilers\b/.test(discussionText)
        const book = reference.book || typed.inspect().book?.id || session.data.anchor.edition || session.chapterTopic?.edition
        resolved = await typed.execute('read_chapter',{chapter:reference.chapter,...(book ? {book} : {}),
          scope:full ? 'chapter' : 'read-so-far'},signal)
        if (current !== session || revision !== session.revision) return
      }
      const chapterContext = resolved?.chapterSource
      if (chapterContext) session.chapterTopic = chapterContext
      const topic = chapterContext ?? (!resolved && !reference ? session.chapterTopic : undefined)
      hooks.trace?.('assistant.context',{readerChapter:chapterNumber(session.data.anchor.chapter),targetChapter:chapterNumber(topic?.chapter ?? '') ??
        (reference && /^\d+$/.test(reference.chapter) ? Number(reference.chapter) : undefined),
        status:resolved?.status ?? 'available',source:chapterContext ? 'chapter' : topic ? 'follow-up' : 'reader'})
      if (resolved && !topic) {
        await replyTo(session,revision,text,resolved?.message || 'I couldn’t load that chapter from your library.')
        return
      }
      const source = topic?.text ?? conversationExcerpt(session.data.source, task !== 'reading-ask')
      if (source.trim().length < 8) throw new Error('Read a little further, then ask again.')
      const about = topic ?? session.data.anchor
      session.view = {...session.view,chapter:about.chapter}
      setView(session, 'thinking', review ? (topic ? `Reviewing ${topic.chapter}` : 'Reviewing what you’ve read') : quiz ? 'Preparing your question' :
        task === 'reading-grade' ? 'Checking your answer' : 'Checking this passage')
      const remembered = task !== 'reading-grade' && hooks.memory && !topic ? await hooks.memory(text,signal) : []
      if (current !== session || revision !== session.revision) return
      const thought = JSON.stringify({latest:text, about:{title:about.title,chapter:about.chapter,scope:topic?.scope ?? 'read-so-far'},
        screen:hooks.screen?.(text).slice(0,1600), question:session.question,
        earlier: session.history.slice(-3).map(({question, reply}) => ({question:question.slice(0,250), reply:reply.slice(0,450)})),
        remembered: remembered.map(({title, chapter, question, reply}) => ({title:title.slice(0,90),chapter:chapter.slice(0,70),
          question:question.slice(0,220),reply:reply.slice(0,330)}))})
      const reply = await server.readingTurn(task, source, thought, session.data.quiz, signal)
      if (current !== session || revision !== session.revision) return
      const evidence = reply.evidence && source.split(excerptGap).some(part => part.includes(reply.evidence)) ? reply.evidence : undefined
      if (session.tvLive?.open && evidence) {
        const localStart = Math.max(0, session.data.anchor.position + session.data.anchor.quote.length - session.data.source.length)
        const exact = (topic?.text || session.data.source).indexOf(evidence)
        // A sampled chapter can contain gaps. Keep the chapter anchor if an exact offset is unavailable.
        const prefix = topic?.text.slice(0,exact) || ''
        const position = topic ? topic.start + (prefix.includes(excerptGap) ? 0 : Math.max(0,exact)) : localStart + Math.max(0,exact)
        session.tvEvidence = {...session.data.anchor,edition:topic?.edition ?? session.data.anchor.edition,
          title:topic?.title ?? session.data.anchor.title,chapter:topic?.chapter ?? session.data.anchor.chapter,quote:evidence,position}
      }
      if (task === 'reading-question') session.question = reply.reply
      if (task === 'reading-grade') session.question = undefined
      const speaking = replyTo(session,revision,text,reply.reply,task === 'reading-question' ? undefined : evidence,false,false,about)
      if (current === session && revision === session.revision && reply.heading && ['source','follow-up','return'].includes(reply.next||'')) {
        const sections=Array.isArray(reply.sections)?reply.sections.filter(s=>s && typeof s.label==='string' && typeof s.body==='string' &&
          typeof s.evidence==='string' && s.evidence.trim().length>=4 && source.split(excerptGap).some(part=>part.includes(s.evidence))).slice(0,3):undefined
        session.card='answer';session.view = {...session.view,heading:reply.heading.slice(0,56),sections,next:reply.next}
        show(session)
        if (sections?.length && session.tvLive?.open)
          void liveChange(session,{action:'visual',turn:revision,layout:/compare|contrast/i.test(text)?'comparison':'sequence',
            heading:reply.heading,sections}).catch(() => {})
      }
      await speaking
    } catch (error) { if (!signal.aborted) fail(session, error) }
  }

  function cardBody(s:Session){
    if(s.card==='section'){
      const section=s.view.sections?.[s.sectionIndex||0]
      return section ? section.body+'  “'+section.evidence+'”' : ''
    }
    return s.card==='source'?s.view.evidence||'':s.view.message
  }
  function cardActions(session:Session){
    const actions = [{id:'follow-up',label:'Ask a follow-up'}, ...(session.view.evidence?[{id:'source',label:'Read quotation'}]:[]), {id:'return',label:'Return to reading'}]
    return [...(session.view.sections||[]).map((s,i)=>({id:'section-'+i,label:s.label})),...actions.sort((a,b)=>Number(b.id===session.view.next)-Number(a.id===session.view.next))]
  }
  return {
    async cardInput(action:string) {
      const s=current
      if (!s?.card || s.view.presentation || !['rewind','advance','toggle'].includes(action)) return false
      s.manualPage = true
      const options=cardActions(s)
      if (s.card==='actions'){
        if(action==='toggle'){
          const picked=options[s.cardSelection||0].id
          if(picked==='return'){close(false);return true}
          if(picked==='follow-up'){setView(s,'listening','Go ahead.');return true}
          if(picked.startsWith('section-')){s.sectionIndex=Number(picked.slice(8));s.card='section'}
          else s.card='source'
          s.offset=0
        }else s.cardSelection=Math.max(0,Math.min(options.length-1,(s.cardSelection||0)+(action==='advance'?1:-1)))
      }else if(action==='toggle'){
        s.card=s.card==='source'?'answer':'actions';s.cardSelection=0;s.offset=0
      }else{
        const total=textPages(cardBody(s)).length
        s.offset=Math.max(0,Math.min(total-1,s.offset+(action==='advance'?1:-1)))
      }
      show(s);armIdle(s);return true
    },
    bookChoices: () => current?.bookChoices,
    choosingBook: () => Boolean(current?.bookChoices?.length),
    async confirmBook(id:string) {
      const session = current
      const selected = session?.bookChoices?.find(choice => choice.id === id)
      if (!selected || !session) return false
      await turn(selected.label,session,id)
      return true
    },
    active: () => Boolean(current),
    interruptReply,
    waitingForSpeech: () => current?.view.phase === 'listening',
    presenting: () => Boolean(current?.view.presentation && !current.suspended),
    readerStatus(context = false) {
      if (!current?.glasses || current.suspended || (!context && !current.view.presentation)) return
      const {phase,name,message} = current.view
      if (phase === 'transcribing') return name + ' · Hearing you'
      if (phase === 'thinking') return name + ' · Working'
      if (current.audioIssue) return name + ' · Audio unavailable'
      if (current.speaking && context) return name + ' · Speaking'
      if (phase === 'error' || phase === 'answer') return name + ' · ' + message.split(/[.!?]/)[0].slice(0,39)
      return name + ' · Listening'
    },
    listening: () => Boolean(current?.glasses && !current.suspended && !current.micIssue &&
      !current.speaking && ['listening','answer','error'].includes(current.view.phase)),
    readyForDirectFollowUp() {
      return Boolean(current?.direct && current.glasses && current.view.phase === 'answer' &&
        !current.speaking && !current.suspended && !current.audioIssue && !current.followUpListening)
    },
    endDirectFollowUp() {
      if (!current?.followUpListening) return false
      current.followUpListening = false
      show(current)
      armIdle(current)
      return true
    },
    continueDirectCapture(keepAnswer = false) {
      const session = current
      if (!session?.direct || !session.glasses || session.suspended) return false
      session.revision++
      session.input.abort()
      session.input = new AbortController()
      session.micIssue = undefined
      session.audioIssue = undefined
      session.speaking = false
      session.followUpListening = keepAnswer && Boolean(session.card) && session.view.phase==='answer'
      if (session.followUpListening) {show(session);return true}
      setView(session,'listening','Say what you’d like to do.')
      return true
    },
    start(glasses: boolean, review = false, detectedWake = false, direct = false) {
      if (current) close(false)
      const data = hooks.snapshot()
      if (!data) return false
      if(review || !glasses || !hooks.control)hooks.pause()
      const abort = new AbortController()
      const session: Session = {data, glasses, detectedWake, direct, history:[], abort,input:new AbortController(), offset:0, reveal:Infinity, revision:0,
        dedicated:review || !glasses,
        view:{name:hooks.name(), chapter:data.anchor.chapter, phase:'listening', message:''}}
      current = session
      if (glasses) hooks.beginVoice?.(session.abort.signal)
      setView(session, 'listening', glasses ? 'Say what you’d like to do.' : 'Ask about the book or control Wordperch.')
      if (review) void turn('Review what I have read in this chapter.', session)
      return true
    },
    turn,
    suspend(value: boolean) {
      const session = current
      if (!session || Boolean(session.suspended) === value) return
      session.suspended = value
      hooks.muteVoice?.(value)
      hooks.trace?.(value ? 'assistant.capture-yielded' : 'assistant.capture-restored')
      clearTimeout(session.idle)
      if (!value) setView(session,'listening','I’m listening.')
      else show(session)
    },
    liveAudio(pcm: Uint8Array) {
      if (current?.glasses && !current.speaking) hooks.liveAudio?.(pcm,current.abort.signal)
    },
    async audio(pcm: ArrayBuffer) {
      const session = current
      if (!session?.glasses) return
      try {
        hooks.trace?.('assistant.audio-received',{bytes:pcm.byteLength,duration:Math.round(pcm.byteLength/32)})
        if (current !== session || !['listening','answer','error'].includes(session.view.phase)) return
        const server = hooks.gateway()
        if (!server) throw new Error('Connect a Wordperch gateway to use voice conversation.')
        setView(session, 'transcribing', 'Transcribing your question')
        const live = await hooks.transcript?.(session.abort.signal)
        const text = live || await server.transcribeAssistant(pcm, session.abort.signal)
        hooks.trace?.('assistant.transcribed',{source:live ? 'realtime' : 'gateway',length:text.length})
        if (current === session) {
          const detectedWake = session.detectedWake
          session.detectedWake = false
          const question = removeWakePhrase(text,hooks.wakeWords(),detectedWake)
          await turn(question,session)
        }
      } catch (error) { fail(session,error) }
      finally { new Uint8Array(pcm).fill(0) }
    },
    directProcessing() {
      if (current?.glasses) {
        current.followUpListening = false
        setView(current,'transcribing','Hearing your request')
      }
    },
    heardSpeech() {
      if (!current || current.heard || current.view.phase !== 'listening') return
      current.heard = true
      show(current)
    },
    microphoneError(message: string) {
      if (!current?.glasses) return
      current.micIssue = 'Mic unavailable'
      if (current.view.phase === 'answer') show(current)
      else setView(current,'error',message)
    },
    close,
    scroll(delta: number) {
      const session = current
      if (!session) return
      session.reveal = Infinity
      session.offset = Math.max(0, Math.min(session.offset + delta, viewRows(session.view).length - 4))
      armIdle(session)
      show(session)
    },
    frame(): HeadsetFrame | undefined {
      const session = current
      if (!session?.glasses || session.suspended || session.view.presentation) return
      const {phase, name} = session.view
      const text = viewRows(session.view)
      const label = phase === 'listening' ? 'Listening' : name
      const status = phase === 'listening' ? (session.heard ? 'Listening ● · Tap to send' : 'Speak · Tap to send') :
        phase === 'answer' ? (session.speaking ? 'Speaking · Tap to read' : session.micIssue ? 'Mic unavailable · Tap to read' :
          session.audioIssue ? 'GPT audio unavailable · Tap to read' : 'Ask a follow-up · Tap to read') : 'Tap to return'
      if(session.card){
        const source=session.card==='source', actions=session.card==='actions'
        const pages=textPages(cardBody(session))
        const body=pages[session.offset] ?? pages[0]
        const title=source?'Supporting quotation':session.card==='section'?session.view.sections?.[session.sectionIndex||0]?.label||name:session.view.heading||name
        const foot=actions?'Scroll to choose · Tap to select':`${session.offset+1}/${pages.length} · ${session.followUpListening ? 'Listening · Swipe to read' : source?'Swipe to read · Tap for answer':'Swipe to read · Tap for actions'}`
        return {word:title,lines:body.split('\n'),status:foot,design:{kind:actions?'menu':'text-page',scope:[name,session.chapterTopic?.title,session.view.chapter].filter(Boolean).join(' · '),
          title,body:actions?undefined:body,options:actions?cardActions(session):undefined,selection:session.cardSelection,foot}}
      }
      return {word:label, lines:text.slice(session.offset, Math.min(session.offset + 4, session.reveal)), status}
    },
  }
}
