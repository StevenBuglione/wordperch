import {nativeHostPort, playHostReply, waitForNativePlayback} from './perch-host'
import { nativeVoiceReceiver } from './native-voice'
import {widgetPublisher} from './widget-reading'
import { readerNotebook, passageFor } from './notebook-reader'
import { chapterAt, firstReadableChapter } from './epub'
import { importEpubToLibrary } from './import-book'
import { isInterruptedStorage } from './indexed-store'
import { keepPendingBook, pendingBooks, forgetPendingBook } from './pending-books'
import { bookFromInput, createLibrary, kavitaBookId, matchesBookId, type Book, type BookProgress } from './library'
import { clampWpm, createReader, DEFAULT_WPM, type Reader } from './reader'
import { Gateway, GatewayError, type CatalogEntry, type Connection, type Locator, type Mirror } from './kavita'
import { cached } from './storage'
import { focusParts } from './focus'
import { progressFromReader, shouldSaveProgress } from './progress'
import { glassesLibrary, type LibraryView } from './glasses-library'
import { browseWords } from './browse-words'
import { exactSpokenBooks, matchSpokenBooks, shelfItems, viewShelf, type ShelfItem, type ShelfScope, type ShelfSort } from './shelf'
import { pageAt, paginate } from './pages'
import { startCadence } from './cadence'
import { renderPhoneShell } from './phone-shell'
import { APP_VERSION } from './version'
import { readingIndex, readingWords, wordPosition, type ReadingWords } from './words'
import { DEFAULT_WORD_SIZE, glassesPlaybackSize, STYLED_WPM_LIMIT, READING_SIZES, INK_LABELS, stepReadingSize, type ReadingSize, type WordSize } from './word-image'
import { readLaunchBook, writeLaunchBook } from './launch-book'
import { LIBRARY_SOURCE, type LibrarySource } from './onboarding'
import { DEFAULT_AGENT_NAME, MAX_AGENT_NAME_LENGTH, normalizeAgentName, type VoicePreference } from './agent-name'
import { conversationExcerpt, createReadingAssistant, type ReaderControlResult, type ReaderVoiceAction } from './reading-assistant'
import { chapterPacket, confirmChapterWord, extendReadingRun, type ChapterProgress } from './chapter-companion'
import { chapterNumber, chapterReferences } from './reader-voice-controls'
import { chapterTarget, type ReaderToolState, type ReaderToolResult } from './reader-tools'
import { createAssistantPanel } from './assistant-panel'
import { createAssistantMemory } from './assistant-memory'
import { createGPTSpeech } from './assistant-speech'
import { createDiagnostics, diagnosticPreference } from './diagnostics'
import { HEADSET_MENU, type ReaderEventAction } from './events'
import { choiceIndex, visibleChoices, type HeadsetView } from './headset-selection'

type Active = {book: Book; reader: Reader; words: ReadingWords} & ReturnType<typeof bookLayout>
import type { GlassesView } from './glasses-layout'
export type HeadsetFrame = {design?:GlassesView; word: string; status: string; titles?: string; lines?: string[]; passage?: {before:string; after:string}; transfer?: true; wordSize?: WordSize; ink?:number; nextWord?: string | null;
  assistantStatus?: true; playing?: true; scene?:number; surface?:string}
type Output = (frame: HeadsetFrame) => Promise<void>
type PlaybackTiming = {roundTrip:number;composeMs?:number;nativeMs?:number;displayWaitMs?:number;gattWaitMs?:number;
  encodeMs?:number;writeMs?:number;ackMs?:number;imageBytes?:number;codec?:string;protectedDataAvailable?:boolean;ok?:boolean}
type GlassesAdjustment = 'reading-speed' | 'text-size' | 'reading-brightness'
type Action = 'quick-menu' | 'notebook' | 'quiz' | 'toggle' | 'slower' | 'faster' | 'rewind' | 'advance' | 'chapters' | 'library' | 'recent' | 'downloaded' | 'browse' | 'resume-book' | 'pause' | 'exit' | GlassesAdjustment
const PAGE_WORDS = 270
const GLASSES_ROWS = 4
const PROFILE = 'flowread.connection.v1'
const ACTIVE_BOOK = 'flowread.active.v1'
const OUTBOX = 'flowread.outbox.v1'
const HEADSET_CHECKPOINT = 'flowread.headset-checkpoint.v1'
const AGENT_NAME = 'wordperch.agent-name'
const VOICE_PREFERENCE = 'wordperch.voice-preference'
const PENDING_AGENT_NAME = 'wordperch.pending-agent-name'
const GLASSES_WPM_PREF = 'flowread.glasses.default-wpm'
const GLASSES_WORD_SIZE_PREF = 'flowread.glasses.word-size'
const WPM_STEP = 10
const timestamp = (time: number | string | undefined) => {
  const numeric = typeof time === 'string' ? Number(time) : time
  if (numeric && Number.isFinite(numeric)) return numeric < 1e12 ? numeric * 1000 : numeric
  return typeof time === 'string' ? Date.parse(time) || 0 : 0
}
const read = <T,>(key: string, fallback: T): T => {
  try { return JSON.parse(localStorage.getItem(key) ?? 'null') ?? fallback } catch { return fallback }
}
const write = (key: string, value: unknown) => localStorage.setItem(key, JSON.stringify(value))
const connectionMessage = 'Could not reach the Wordperch gateway. Check the address and network connection.'
const contentsFor = (book: Book) => book.contents ?? book.chapters.map(({title, startIndex}) => ({title, startIndex, level: 0}))
const legacySpines = (book: Book) => book.chapters.flatMap(chapter => chapter.spineIndex ?
  [{spineIndex: chapter.spineIndex, startIndex: chapter.startIndex}] : [])
const spineStarts = (book: Book) => book.spines ?? legacySpines(book)
function bookLayout(book: Book, words: ReadingWords, pageWords: number) {
  // EPUB navigation and older bookmarks are stored in whitespace coordinates.
  const boundary = (index: number) => words.legacyStarts[index] ?? words.tokens.length
  const chapters = book.chapters.map(chapter => {
    const startIndex = boundary(chapter.startIndex)
    return {...chapter, startIndex, wordCount: boundary(chapter.startIndex + chapter.wordCount) - startIndex}
  })
  const contents = contentsFor(book).map(chapter => ({...chapter, startIndex: boundary(chapter.startIndex)}))
  return {chapters, contents, pages: paginate(book.text, words.tokens, chapters, pageWords),
    headings: new Set(book.headings?.map(boundary))}
}
function duration(words: number, wpm: number) {
  if (words > 0 && words < wpm) return '<1 min'
  const minutes = Math.ceil(words / wpm)
  return minutes >= 60 ? `${Math.floor(minutes / 60)}h ${minutes % 60}m` : `${minutes} min`
}
function node<K extends keyof HTMLElementTagNameMap>(tag: K, className: string, content?: string) {
  const el = document.createElement(tag)
  el.className = className
  if (content !== undefined) el.textContent = content
  return el
}

export function mount({native, hostedGateway, sharedGateway}: {native: boolean; hostedGateway?: string; sharedGateway?: string}) {
  let searchQuery = ''
  const savedAgentName = normalizeAgentName(read<unknown>(AGENT_NAME, DEFAULT_AGENT_NAME))
  let agentName = [...savedAgentName].length <= MAX_AGENT_NAME_LENGTH ? savedAgentName : DEFAULT_AGENT_NAME
  const savedVoice = read<Partial<VoicePreference>>(VOICE_PREFERENCE,{})
  let voicePreference = {wake:savedVoice.wake === true, speak:savedVoice.speak ?? Boolean(nativeHostPort()),
    pronounced:typeof savedVoice.pronounced === 'string' ? savedVoice.pronounced : ''}
  let pendingAgentName = read<string | undefined>(PENDING_AGENT_NAME,undefined)
  let syncingAgentName = false
  let voicePreferenceChanged: (() => void) | undefined
  let headsetInput: ((action: ReaderEventAction) => Promise<boolean>) | undefined
  renderPhoneShell(document.querySelector('#app')!, {
    onSearch(query) { searchQuery = query; drawShelf() },
    showGatewayAddress: !sharedGateway,
    onChooseSource: selectLibrarySource,
    agentName,
    onSaveAgentName(name) {
      pendingAgentName = name
      const stored = applyAgentName(name)
      void syncAgentName()
      try { write(PENDING_AGENT_NAME,name) } catch { return false }
      return stored
    },
    voicePreference,
    receiver:nativeVoiceReceiver(()=>gateway ?? (profile ? new Gateway(profile):null)),
    diagnosticLogs: diagnosticPreference(),
    onDiagnosticLogs: value => diag.setEnabled(value),
    onSaveVoicePreference(value) {
      if (value.speak && !voicePreference.speak) gptSpeech.prepare()
      voicePreference = value
      diag.mark('app.voice-settings')
      voicePreferenceChanged?.()
      try { write(VOICE_PREFERENCE, value) } catch { /* Keep this setting for the current session. */ }
    },
    onVoiceSample() {
      return gptSpeech.sample('This is '+agentName+'. Your Wordperch audio is ready.')
    },
  })

  const el = <T extends HTMLElement = HTMLElement>(id: string) => document.getElementById(id)! as T
  const library = createLibrary()
  const shelf = el('shelf'), view = el('reader'), article = el('page')
  const fileInput = el<HTMLInputElement>('file')
  const wpm = el<HTMLInputElement>('wpm'), setup = el<HTMLDialogElement>('setup')
  const chapters = el<HTMLDialogElement>('chapters')
  const appearance = el<HTMLDialogElement>('reader-appearance')
  const playback = el<HTMLDialogElement>('reader-playback')
  const localOnly = new URLSearchParams(location.search).has('phone')
  const savedProfile = read<(Connection & {token?: string}) | null>(PROFILE, null)
  let librarySource = read<LibrarySource | null>(LIBRARY_SOURCE, null)
  const matchingProfile = !sharedGateway || savedProfile?.url === sharedGateway ? savedProfile : null
  const defaultGateway = hostedGateway ?? sharedGateway
  let profile: Connection | null = matchingProfile?.url ? {url: matchingProfile.url, accessKey: matchingProfile.accessKey}
    : defaultGateway ? {url: defaultGateway} : null
  if (matchingProfile?.token !== undefined) write(PROFILE, profile)
  const shouldOnboard = !librarySource && !matchingProfile?.url && !hostedGateway
  let gateway = profile && librarySource !== 'files' && !shouldOnboard ? new Gateway(profile) : null
  // Files-only readers may use a private gateway they explicitly connected before.
  const filesDashboard=matchingProfile?.url ? new Gateway(matchingProfile) : null
  const dashboardServer=()=>gateway ?? (librarySource==='files'?filesDashboard:null)
  const dashboard=widgetPublisher(dashboardServer)
  let visitAt=0
  let visitCover:string|undefined
  function selectVisit(book:Book,explicit:boolean){
    const prior=read<{id:string; at:number}|null>('wordperch.widget.visit',null)
    // A passive restore must not publish an old position over another device.
    visitAt=explicit ? Math.max(Date.now(),(prior?.at??0)+1) : 0
    if(!active || active.book.id!==book.id)visitCover=undefined
    if(explicit){
      try{write('wordperch.widget.visit',{id:book.id,at:visitAt})}catch{}
    }
  }
  function updateDashboard(){
    const endpoint=dashboardServer()
    if(!endpoint || !active || following || !visitAt)return
    const {book,chapters,reader,words}=active
    if(book.source && book.source!==endpoint.url)return
    const state=reader.getState()
    const position=wordPosition(words,state.index)
    dashboard.update({...position,wpm:state.wpm,spine:chapterAt(spineStarts(book),position.index)?.spineIndex??1,id:book.kavitaId??'local:'+book.id,edition:book.edition??book.id,
      openedAt:visitAt,savedAt:Date.now(),title:book.title,chapter:chapterAt(chapters,state.index)?.title??'',
      fraction:state.progress,complete:state.complete,cover:visitCover})
  }
  let assistantInvocation = 0
  let lastReadyTone = 0
  let nextDiagnosticHeartbeat = 0
  const hostPort = nativeHostPort()
  function shareVoiceProfile() {
    hostPort?.postMessage({voiceGateway:profile?.url ?? defaultGateway ?? '',accessKey:profile?.accessKey ?? ''})
  }
  shareVoiceProfile()
  let directVoice = false
  let directPlayback = false
  const playbackSample:{timing?:PlaybackTiming} = {}
  function takePlaybackTiming() {
    const timing = playbackSample.timing
    delete playbackSample.timing
    return timing
  }
  let displayedHeadset:ReaderToolState['glassesScreen']
  let displaySignature = ''
  let sceneNumber = 0
  function phoneScreen() {
    const sheet = document.querySelector<HTMLDialogElement>('dialog[open]')
    return sheet?.id || (view.hidden ? 'library' : 'reader')
  }
  function traceHeadset(frame: HeadsetFrame) {
    const kind = frame.playing ? 'playing' : frame.surface || frame.design?.kind || 'menu'
    const page = frame.design?.foot?.match(/^(\d+)\/(\d+)\s·/)
    const title = kind === 'playing' ? 'Reading' : (frame.design?.title || frame.word).slice(0,100)
    displayedHeadset = {kind,title,page:page ? +page[1] : undefined,pages:page ? +page[2] : undefined}
    const signature = JSON.stringify([kind,title,frame.design?.selection,displayedHeadset.page])
    if (signature !== displaySignature) {
      displaySignature = signature
      sceneNumber++
      diag.mark('display.frame',{scene:sceneNumber,glassesScreen:kind,page:displayedHeadset.page,pages:displayedHeadset.pages,
        selected:frame.design?.selection,source:'reader'})
    }
    frame.scene = sceneNumber
  }
  const diag = createDiagnostics(() => gateway ?? (profile ? new Gateway(profile) : null),() => ({
    client:directVoice || hostPort ? 'perch' : hostedGateway ? 'hosted' : native ? 'iphone' : localOnly ? 'web' : 'even', visibility:document.visibilityState,
    online:navigator.onLine, glasses:Boolean(output), book:Boolean(active && !view.hidden), playing:playlist,
    wpm:active?.reader.getState().wpm, screen:picker ? pickerMode : view.hidden ? 'library' : 'reader',
    turn:assistantInvocation, wake:voicePreference.wake, speak:voicePreference.speak, phoneScreen:phoneScreen(),
    glassesScreen:displayedHeadset?.kind, scene:displayedHeadset ? sceneNumber : undefined,
    readerChapter:active ? chapterNumber(chapterAt(active.chapters,active.reader.getState().index)?.title || '') : undefined,
  }))
  const gptSpeech = createGPTSpeech(() => gateway ?? (profile ? new Gateway(profile) : null),diag.mark,
    () => document.hidden && /iPhone|iPad|iPod/i.test(navigator.userAgent))
  function primeVoiceOnInteraction(){
    if(!voicePreference.speak)return
    gptSpeech.prepare()
    document.removeEventListener('click',primeVoiceOnInteraction,true)
  }
  document.addEventListener('click',primeVoiceOnInteraction,true)
  const assistantMemory = createAssistantMemory(() => gateway ?? (profile ? new Gateway(profile) : null))
  function applyAgentName(name: string) {
    if (agentName !== name) {
      agentName = name
      voicePreference = {...voicePreference,pronounced:''}
      window.dispatchEvent(new CustomEvent('wordperch-agent-renamed',{detail:{name,voicePreference}}))
      voicePreferenceChanged?.()
    }
    try { write(AGENT_NAME,agentName); write(VOICE_PREFERENCE,voicePreference); return true } catch { return false }
  }
  async function syncAgentName() {
    if (syncingAgentName || !profile || !navigator.onLine) return
    syncingAgentName = true
    const server = gateway ?? new Gateway(profile)
    const pending = pendingAgentName
    try {
      const remote = await server.assistantName(pending)
      if (profile?.url !== server.url || pending !== pendingAgentName) return
      if (remote) {
        applyAgentName(normalizeAgentName(remote))
        if (pending) {
          pendingAgentName = undefined
          localStorage.removeItem(PENDING_AGENT_NAME)
        }
      } else if (agentName !== DEFAULT_AGENT_NAME) {
        await server.assistantName(agentName)
      }
    } catch { /* An older or offline gateway leaves the saved device preference available. */ }
    finally {
      syncingAgentName = false
      if (pending !== pendingAgentName && pendingAgentName) void syncAgentName()
    }
  }
  const catalogKey = (url: string) => `library:${url}`
  const canUseHeadset = !native && !localOnly
  let catalog = canUseHeadset && gateway ? read<CatalogEntry[]>(catalogKey(gateway.url), []) : []
  let books: Book[] = pendingBooks(gateway?.url)
  let reconcilingBooks = false
  const sessionPending = new Map<string,Book>()
  let active: Active | null = null
  let output: Output | null = null
  let usedHeadset = false
  let startupInteraction = false
  let resumeStatus: 'looking' | 'empty' | 'unavailable' | undefined
  let resuming = false
  let launchCopy: Book | undefined
  let failedDownload: CatalogEntry | undefined
  let downloadJob: AbortController | undefined
  let downloading: HeadsetFrame | undefined
  let catalogRequest: {server: Gateway; promise: Promise<void>} | undefined
  let lastCatalogSync = 0
  let catalogIssue = false
  let syncRetry: number | undefined
  let retryMs = 4000
  let playlist = false
  let picker = false
  let pickerIndex = 0
  let pickerMode: 'library' | 'chapters' | 'words' = 'library'
  let libraryView: LibraryView = {kind:'home'}
  const gatewayAppRow: [string,string][] = hostPort ? [['Perch apps','gateway-apps']] : []
  let quickPage:'root'|'reading'|'book'|'chapter'|undefined, quickIndex=0
  function quickRows():[string,string][] {
    if(quickPage==='chapter')return [['Pause at chapter end','stop-on'],['Continue across chapters','stop-off']]
    if(quickPage==='reading')return [['Reading speed','reading-speed'],['Text size','text-size'],['Browse words','browse'],['Chapter stop','chapter'],['Reading brightness','reading-brightness']]
    if(quickPage==='book')return [['Contents','chapters'],['Dictate note','take-note'],['Chapter quiz','quiz'],['Define this word','define']]
    if(downloading)return [['Return to download','dismiss'],['Cancel download','cancel-download']]
    if(picker || !active)return [...(active?[['Back to book','resume-book'] as [string,string]]:[]),['Search by voice','voice-search'],['Library','library'],['Notebook','notebook'],...gatewayAppRow]
    return [['Reading controls','reading'],['Book and chapters','book'],['Notebook','notebook'],['Talk to '+agentName,'assistant'],['Library','library'],...gatewayAppRow]
  }
  function quickFrame():HeadsetFrame|undefined{
    if(!quickPage)return
    const title=({root:'Quick actions',reading:'Reading controls',book:'Book and chapters',chapter:'Chapter stop'})[quickPage]
    const rows=quickRows()
    quickIndex=Math.min(quickIndex,rows.length-1)
    return {word:title,lines:rows.map(([label],i)=>(i===quickIndex?'› ':'  ')+label),status:'Scroll to choose · Tap to open',design:{
      scope:quickPage==='root'?active?.book.title||'Wordperch':'Quick actions',title,options:rows.map(([label])=>({label})),selection:quickIndex}}
  }
  async function quickBack(){
    if(!quickPage)return false
    quickPage=quickPage==='chapter'?'reading':quickPage==='root'?undefined:'root';quickIndex=0
    await publish();return true
  }
  async function quickSelect(index:number){
    const next=quickRows()[index]?.[1]
    if(!next)return
    quickIndex=0
    if(next==='reading'||next==='book'||next==='chapter'){
      quickPage=next
      if(next==='chapter')quickIndex=stopAtChapter.checked?0:1
    }else{
      quickPage=undefined
      if(next==='stop-on'||next==='stop-off')await readerControl({action:'chapter-pause',value:next==='stop-on'?'on':'off'},true)
      else if(next==='cancel-download')cancelDownload()
      else if(next==='gateway-apps')hostPort?.postMessage({home:true})
      else if(next==='define'){
        const word=active?.reader.getState().frame.current
        if(word && openReadingAssistant(true))void readingAssistant.turn('What does “'+word+'” mean in this passage?')
      }else if(next==='assistant'||next==='take-note'||next==='voice-search'){
        // The SDK serializes ring input. Dispatch after this ring event releases its queue.
        void headsetInput?.(next).catch(()=>{})
      }else if(next!=='dismiss'){await action(next as Action,true);return}
    }
    await publish()
  }
  let editionPreview:{item:ShelfItem;jacket?:string;art:Promise<string|undefined>}|undefined
  let libraryTrail: {view: LibraryView; index: number}[] = []
  let voiceOverlay: HeadsetFrame | undefined
  let wakeStatus = ''
  let assistantWasPlaying = false
  let adjustment: {kind: GlassesAdjustment; resume: boolean; enteringFast?: boolean} | undefined
  const rememberedSize = read<ReadingSize>(GLASSES_WORD_SIZE_PREF, DEFAULT_WORD_SIZE)
  const storedInk=read<number>('wordperch.reading-ink',4)
  let readingInk=[1,2,3,4].includes(storedInk)?storedInk:4
  const sizeLabel=()=>glassesWordSize==='system'?'System font':glassesWordSize+' px'
  let glassesWordSize = READING_SIZES.includes(rememberedSize) ? rememberedSize : DEFAULT_WORD_SIZE
  let defaultGlassesWpm = clampWpm(read(GLASSES_WPM_PREF, DEFAULT_WPM))
  let shelfScope: ShelfScope = 'all'
  let shelfSort = read<ShelfSort>('flowread.shelf-sort', 'title')
  let shelfLayout = read<'list' | 'grid'>('flowread.shelf-layout', 'grid')
  let cancelCadence: (() => void) | undefined
  let tickSequence = 0
  let measuredPace: {target: number; sent: number} | undefined
  let displayError: string | undefined
  const pendingBookmarks = new Map<string, BookProgress>()
  let persistingBookmarks = false
  let writing = false
  let mirrorInFlight = false
  let queuedFrame: Omit<Mirror, 'time'> | undefined
  let mirrorAbort: AbortController | undefined
  let following = false
  let ignoredMirrorBook = ''
  let mirrorIdleSince = 0
  let pageKey = ''
  let pageWords = PAGE_WORDS
  let readerTools = false
  let highlight: HTMLElement | null = null
  let bookCardsVersion = 0
  let fontScale = read('flowread.font-scale', 0)
  const stopAtChapter = el<HTMLInputElement>('stop-at-chapter')
  stopAtChapter.checked = read('wordperch.pause-at-chapter',true)
  stopAtChapter.onchange = () => write('wordperch.pause-at-chapter',stopAtChapter.checked)
  const chapterProgress = new Map<string,ChapterProgress>()
  const chapterRuns = new Map<string,{first:number;last:number}>()
  function verifiedWords(edition: string) {
    let saved = chapterProgress.get(edition)
    if (!saved) {
      saved = read<ChapterProgress>('wordperch.chapter-evidence:' + edition,{})
      chapterProgress.set(edition,saved)
    }
    return saved
  }
  function confirmReadWord(session: Active, index: number, chapter: NonNullable<ReturnType<typeof chapterAt<Active['chapters'][number]>>>) {
    const edition = session.book.edition || session.book.id
    const key = `${edition}:${chapter.startIndex}`
    chapterRuns.set(key,extendReadingRun(chapterRuns.get(key),index))
    const current = verifiedWords(edition)
    const next = confirmChapterWord(current,chapter.startIndex,index)
    if (next === current) return
    chapterProgress.set(edition,next)
    if ((index - chapter.startIndex)%20 === 0 || index+1 === chapter.startIndex+chapter.wordCount) {
      try { write('wordperch.chapter-evidence:' + edition,next) } catch { /* Reading continues when storage is unavailable. */ }
    }
  }
  const assistantPanel = createAssistantPanel(el<HTMLDialogElement>('assistant-sheet'),text => void readingAssistant.turn(text),
    () => readingAssistant.close(false),id => {void readingAssistant.confirmBook(id)})
  const readingAssistant = createReadingAssistant({
    gateway: () => gateway ?? (profile ? new Gateway(profile) : null),
    snapshot() {
      const context = assistantContext()
      if (!context) return {source:'',anchor:{edition:'',title:'Library',chapter:'Library',quote:'',position:0},quiz:notebook.assistantSettings()}
      if(notebook.selectedNote())return {source:context.source,anchor:context.anchor,quiz:notebook.assistantSettings()}
      const quote = context.source.slice(-400)
      return {source:context.source, anchor:{...context.anchor,quote,position:context.cutoff - quote.length}, quiz:notebook.assistantSettings()}
    },
    name: () => agentName,
    pause() { readerEdits++; stop(); draw(); saveInBackground() },
    resume(glasses) {
      if (!active || following || view.hidden || (glasses && !output)) return
      const marker = read<{edition:string; index:number} | undefined>('wordperch.chapter-stop', undefined)
      if (marker?.edition === (active.book.edition || active.book.id) && marker.index === active.reader.getState().index)
        startNextChapter()
      else if (!playlist) void action('toggle',glasses)
    },
    changed(view, glasses) {
      if (glasses) {
        voicePreferenceChanged?.()
        if(playlist)return
        void publish().catch(pauseOnError)
      } else assistantPanel(view)
    },
    save: (anchor,text,edits,queuedId) => notebook.saveAssistantNote(anchor,text,edits,queuedId),
    chapterVisual(request,kind) {
      const reading = activeReadingContext()
      if (!reading) return 'Open a book on the reading device first.'
      const {book, reader, words} = reading
      const position = reader.getState().index
      const current = chapterAt(reading.chapters,position)
      const reference = chapterReferences(request)[0]
      if (reference?.book && ![book.title,book.id,book.edition].some(name => name?.toLocaleLowerCase() === reference.book!.toLocaleLowerCase()))
        return 'Open that edition in the reader so I can keep the visual within your reading progress.'
      const choices = reference?.chapter === 'previous' && current ? [chapterAt(reading.chapters,current.startIndex-1)] :
        reference && reference.chapter !== 'current' ? chapterTarget(reading.chapters,reference.chapter) : [current]
      let target = choices.length === 1 ? choices[0] : undefined
      const explicitWhole = /\b(?:full|whole|entire) chapter\b/i.test(request)
      if (explicitWhole || kind === 'characters') {
        const toc = reading.contents.filter(item => item.startIndex < words.tokens.length)
        const chapter = reference && !['current','previous'].includes(reference.chapter) ? chapterTarget(toc,reference.chapter)[0] :
          chapterAt(toc,target?.startIndex ?? position)
        if (chapter) {
          const next = toc.find(item => item.startIndex > chapter.startIndex && item.level <= chapter.level)
          target = {...target,title:chapter.title,startIndex:chapter.startIndex,wordCount:(next?.startIndex ?? words.tokens.length)-chapter.startIndex,
            frontMatter:Boolean(chapterAt(reading.chapters,chapter.startIndex)?.frontMatter)}
        }
      }
      if (!target || target.frontMatter || !target.wordCount) return 'I couldn’t resolve that chapter in this edition.'
      if (target.startIndex > position) return `You haven’t reached ${target.title}. I can show what you’ve read so far.`
      const edition = book.edition || book.id
      const confirmed = verifiedWords(edition)
      const limit = Math.min(target.startIndex + target.wordCount,words.tokens.length)
      const run = chapterRuns.get(`${edition}:${target.startIndex}`)
      const prefix = confirmed[target.startIndex] ?? target.startIndex-1
      const readRun = Boolean(run && run.last > prefix && run.first <= position)
      const last = explicitWhole ? limit-1 : Math.min(limit-1,position,readRun ? run!.last : prefix)
      if (last < target.startIndex) {
        if (kind === 'characters') return {edition,book:book.title,bookId:book.kavitaId,chapter:target.title,cutoff:0,complete:false,partial:true,passages:[]}
        return 'I don’t have reading history for this chapter yet. Play a few lines to recap what you’ve read, or say “Recap the full chapter on TV.”'
      }
      const cutoff = words.tokens[last]?.end
      const partial = !explicitWhole && readRun && run!.first > prefix+1
      let first = partial ? run!.first : target.startIndex
      if (!partial && kind === 'characters' && /\b(?:story so far|through|family tree|how .+ related)\b/i.test(request)) {
        for (const prior of reading.chapters.filter(c => !c.frontMatter && c.startIndex < first).reverse()) {
          if (confirmed[prior.startIndex] !== prior.startIndex+prior.wordCount-1 || first !== prior.startIndex+prior.wordCount) break
          first = prior.startIndex
        }
      }
      const start = words.tokens[first]?.start
      if (start === undefined || cutoff === undefined) return 'There’s no readable text in that scope yet.'
      const packet = chapterPacket(edition,book.title,target.title,book.text,start,cutoff,!partial && last === limit-1,partial)
      return packet && {...packet,bookId:book.kavitaId,fullChapter:explicitWhole}
    },
    speak: (text,signal,progress,connectionSignal) => voicePreference.speak ? (directVoice ? playHostReply(text,signal,progress) : gptSpeech.speak(text,signal,progress,connectionSignal)) : undefined,
    liveAudio: (pcm,signal) => {if (voicePreference.speak) gptSpeech.sendAudio(pcm,signal)},
    transcript: signal => voicePreference.speak && !document.hidden ? gptSpeech.transcript(signal) : Promise.resolve(undefined),
    remember: assistantMemory.remember,
    memory: assistantMemory.context,
    trace: diag.mark,
    beginVoice: signal => {if (voicePreference.speak && !directVoice) gptSpeech.begin(signal)},
    muteVoice: gptSpeech.mute,
    screenKey() {
      const screen=headsetView()
      return JSON.stringify([active?.book.id,active && chapterAt(active.chapters,active.reader.getState().index)?.title,
        screen.title,screen.choices,screen.selected,notebook.selectedNote()?.revision])
    },
    screen(request) {
      const state = active?.reader.getState()
      const headset = output ? headsetView() : undefined
      const libraryMatches = /\b(book|chapter|title|author|novel|find|open|read|search|looking for)\b/i.test(request)
        ? matchSpokenBooks(allBooks(),request.replace(/\b(?:go to|chapter|open|read|i want|to|find|search for|looking for)\b/gi,' '))
            .slice(0,6).map(({entry,book}) => ({id:entry.id,title:entry.title,author:entry.author,downloaded:!!book})) : undefined
      return JSON.stringify({screen:picker ? pickerMode : view.hidden ? 'library' : 'reader', book:active?.book.title, speed:state?.wpm,
        chapter:state && active ? chapterAt(active.chapters,state.index)?.title : undefined, playing:playlist,libraryMatches,
        selectedNote:notebook.selectedNote()?.text.slice(0,1500),recent:viewShelf(allBooks(),'recent','recent').slice(0,5).map(item => item.entry.title),
        glasses:headset && {screen:headset.title,details:headset.description?.slice(0,350),choices:visibleChoices(headset).map(label => label.slice(0,100)),selected:headset.choices[headset.selected]?.slice(0,100),
          menu:HEADSET_MENU.filter(item => item.action !== 'assistant').map(item => item.label)}})
    },
    hasChoice: text => {
      if (!output) return false
      const screen = headsetView()
      return choiceIndex(screen.choices,text,screen.selected) !== undefined
    },
    control: readerControl,
    tools:{inspect:inspectReaderTools,execute:executeReaderTool},
    wakeWords: () => [agentName, voicePreference.pronounced].filter(Boolean),
  })
  function assistantContext() {
    const note=notebook.selectedNote()
    if(note?.quote)return {anchor:note,source:note.quote,excerptStart:note.position,chapterStart:note.position,cutoff:note.position+note.quote.length}
    if (!active?.words.tokens.length) return
    const i = active.reader.getState().index
    return passageFor(active.book,active.words,i,chapterAt(active.chapters,i))
  }
  function activeReadingContext() {
    // The glasses may be reading while the phone shows the library or a sheet.
    if (active && (!view.hidden || output && (!picker || pickerMode !== 'library'))) return active
  }
  function openReadingAssistant(glasses: boolean, review = false, detectedWake = false, direct = false) {
    if (following) {
      diag.mark('assistant.activation-blocked',{reason:'mirror'})
      return false
    }
    if (review && notebook.active()) notebook.close()
    const wasPlaying = playlist
    const continuing = direct && directVoice && readingAssistant.active()
    directVoice = direct
    if (!continuing || wasPlaying) assistantWasPlaying = wasPlaying
    if (direct && wasPlaying) {
      stop()
      draw()
      saveInBackground()
    }
    if (direct && quickPage) quickPage = undefined
    if (continuing && readingAssistant.continueDirectCapture()) return true
    assistantInvocation++
    diag.mark('assistant.activation',{source:review ? 'review' : detectedWake ? 'wake' : glasses ? 'ring' : 'phone'})
    return readingAssistant.start(glasses, review, detectedWake, direct)
  }
  function inspectReaderTools():ReaderToolState {
    const screen = headsetView()
    const reading = activeReadingContext()
    const state = reading?.reader.getState()
    const book = reading && state ? {id:reading.book.edition || reading.book.id,title:reading.book.title,
      chapter:chapterAt(reading.chapters,state.index)?.title,index:state.index,wpm:state.wpm,playing:playlist} : undefined
    const start = Math.floor(screen.selected / GLASSES_ROWS) * GLASSES_ROWS
    const choices = visibleChoices(screen).map((label,i)=>({id:`choice:${start+i}`,label:label.slice(0,180),focused:start+i===screen.selected}))
    const revision = JSON.stringify([openGeneration,readerEdits,screen.title,screen.selected,
      readingContextVisible() ? pickerIndex : undefined,choices.map(({label})=>label),book?.wpm,playlist,Boolean(output),following])
    return {revision,screen:screen.title,book,choices,headset:Boolean(output),phoneScreen:phoneScreen(),
      glassesScreen:output ? displayedHeadset : undefined}
  }

  let downloadStatus:ReaderToolResult['progress']
  async function executeReaderTool(name:string,args:Record<string,string|number|boolean>,signal:AbortSignal):Promise<ReaderToolResult> {
    signal.throwIfAborted()
    const result = (status:ReaderToolResult['status'],message?:string,extra?:Partial<ReaderToolResult>):ReaderToolResult =>
      ({status,message,...extra,state:inspectReaderTools()})
    const glasses = Boolean(output)
    if (name === 'inspect_reader') return result('available')
    if (name === 'search_library') {
      const query = String(args.query || '').trim()
      if (!query) return result('invalid_arguments')
      const items = allBooks()
      const exact = exactSpokenBooks(items,query)
      const matches = exact.length ? exact : matchSpokenBooks(items,query,{spoken:true})
      const candidates = matches.slice(0,5).map(({entry})=>({id:entry.id,title:entry.title,author:entry.author,
        label:entry.author ? `${entry.title} by ${entry.author}` : entry.title}))
      return result(candidates.length ? 'available' : 'not_found',undefined,{candidates,exact:exact.length===1})
    }
    if (name === 'list_library') {
      const scope = args.scope === 'downloaded' || args.scope === 'recent' ? args.scope : 'all'
      const facet = (value:string,query:unknown) => !query || value.toLocaleLowerCase().includes(String(query).toLocaleLowerCase())
      const matches = viewShelf(allBooks(),scope,scope==='recent'?'recent':'title').filter(({entry}) =>
        facet(entry.author,args.author) && facet(entry.genres?.join(' ') || '',args.genre))
      const start = typeof args.cursor==='number' ? args.cursor : 0
      const page = matches.slice(start,start+20)
      return result('available',undefined,{total:matches.length,nextCursor:start+20<matches.length ? start+20 : undefined,
        candidates:page.map(({entry})=>({id:entry.id,title:entry.title,author:entry.author,
          label:entry.author ? `${entry.title} by ${entry.author}` : entry.title}))})
    }
    if (name === 'download_status') return result('available',undefined,{progress:downloadStatus})
    if (name === 'list_contents') return result('available',undefined,{edition:active?.book.edition || active?.book.id,
      contents:active?.contents.slice(0,100).map(c=>({id:`chapter:${c.startIndex}`,title:c.title.slice(0,160),level:c.level})) ?? []})
    if (name === 'read_chapter') {
      let reading = activeReadingContext()
      let book = reading?.book
      const requestedBook = typeof args.book === 'string' ? args.book.trim() : ''
      if (requestedBook && (!book || ![book.title,book.id,book.edition,book.kavitaId,`${book.title} by ${book.author}`].some(label=>label && label.toLocaleLowerCase()===requestedBook.toLocaleLowerCase()))) {
        const exact = allBooks().filter(item=>item.entry.id===requestedBook || item.book?.edition===requestedBook || item.book?.id===requestedBook)
        const matches = exact.length ? exact : exactSpokenBooks(allBooks(),requestedBook)
        if (matches.length !== 1) {
          const choices = (matches.length ? matches : matchSpokenBooks(allBooks(),requestedBook,{spoken:true})).slice(0,3)
          return result(choices.length ? 'needs_choice' : 'not_found', choices.length ?
            `Which book did you mean? ${choices.map(item=>item.entry.title + (item.entry.author ? ' by '+item.entry.author : '')).join(', ')}.` :
            `I couldn’t find ${requestedBook} in your library.`, {candidates:choices.map(({entry})=>({id:entry.id,title:entry.title,author:entry.author,label:entry.title}))})
        }
        book = matches[0].book
        if (!book) return result('unavailable',`${matches[0].entry.title} needs to be downloaded before I can review its chapters.`)
        if (reading?.book.id !== book.id) reading = undefined
      }
      if (!book) return result('not_found','Which book should I use? Open a book or say its full title.')
      const {tokens,legacyStarts} = reading?.words ?? readingWords(book.text)
      const contents = (reading?.contents ?? contentsFor(book).map(chapter=>({...chapter,startIndex:legacyStarts[chapter.startIndex] ?? tokens.length})))
        .filter(chapter=>chapter.startIndex<tokens.length).sort((a,b)=>a.startIndex-b.startIndex)
      const position = reading?.reader.getState().index ?? readingIndex({tokens,legacyStarts},book.progress)
      const current = chapterAt(contents,position)
      const key = String(args.chapter || 'current')
      const relative = key === 'current' ? current : current && chapterAt(contents,current.startIndex-1)
      const matches = key === 'current' || key === 'previous' ? (relative ? [relative] : []) : chapterTarget(contents,key)
      const labels = new Map(matches.map(chapter=>[chapter.startIndex,chapter]))
      if (labels.size !== 1) return result(labels.size ? 'needs_choice' : 'not_found',labels.size ?
        `Several sections in ${book.title} match. Which one did you mean?` : `I couldn’t find that chapter in ${book.title}.`,
        {contents:[...labels.values()].slice(0,5).map(c=>({id:`chapter:${c.startIndex}`,title:c.title,level:c.level}))})
      const target = labels.values().next().value!
      const next = contents.find(chapter=>chapter.startIndex>target.startIndex && chapter.level<=target.level)
      const safeEnd = next?.startIndex ?? tokens.length
      const full = args.scope==='chapter'
      const readSoFar = !full && target.startIndex >= (current?.startIndex ?? position)
      if (target.startIndex > position && readSoFar)
        return result('unavailable',`You haven’t reached ${target.title}. Ask for the full chapter if you’d like to include spoilers.`)
      const limit = readSoFar ? Math.min(safeEnd,position+1) : safeEnd
      const start = tokens[target.startIndex]?.start
      const end = tokens[limit-1]?.end
      if (start === undefined || end === undefined || end <= start) return result('unavailable',`There’s no readable text yet for ${target.title}.`)
      const source = conversationExcerpt(book.text.slice(start,end),true)
      return result('available',undefined,{chapterSource:{title:book.title,chapter:target.title,edition:book.edition || book.id,start,end,
        scope:readSoFar ? 'read-so-far' : 'chapter',text:source}})
    }
    if (following) return result('unavailable','This reader is following another device.')
    if (name === 'cancel_download') {
      if (!downloadJob) return result('not_found','No book is downloading.')
      cancelDownload()
      await publish().catch(pauseOnError)
      return result('applied','Cancelled the download.')
    }
    if (name === 'open_edition') {
      const item = allBooks().find(({entry})=>entry.id===args.edition_id)
      if (!item) return result('not_found','That edition is no longer in the library.')
      let opened = false
      let targetError = ''
      const startRevision = inspectReaderTools().revision
      const chapter = typeof args.chapter === 'string' ? args.chapter : undefined
      const commit = async (book:Book) => {
        if (signal.aborted || (item.book && inspectReaderTools().revision !== startRevision)) return false
        let index:number|undefined
        let title:string|undefined
        if (chapter) {
          const matches = chapterTarget(contentsFor(book),chapter)
          if (matches.length !== 1) {
            targetError = matches.length ? `I found several matching chapters in ${book.title}. Which heading did you mean?` :
              `I couldn’t find Chapter ${chapter.replace(/^chapter\s+/i,'')} in ${book.title}.`
            return false
          }
          const target = matches[0]
          index = target.startIndex
          title = target.title
        }
        assistantWasPlaying = false
        quickPage = undefined
        if (notebook.active()) notebook.close()
        await openBook(book,undefined,true,index)
        opened = Boolean(active && !view.hidden && matchesBookId(active.book,book.id))
        if (opened && chapter) saveInBackground()
        return opened && (!title || active?.reader.getState().index === active?.words.legacyStarts[index!])
      }
      const unsubscribe = () => {if (glasses && downloadJob === ownedJob) cancelDownload()}
      let ownedJob:AbortController|undefined
      signal.addEventListener('abort',unsubscribe,{once:true})
      try {
        if (item.book) opened = await commit(item.book)
        else {
          if (downloadJob) return result('unavailable','Another book is downloading.')
          const opening = download(item.entry,undefined,glasses,undefined,commit)
          ownedJob = downloadJob
          opened = Boolean(await opening)
        }
      } finally { signal.removeEventListener('abort',unsubscribe) }
      const state = inspectReaderTools().book
      return opened && state ? result('applied',`Opened ${state.title}${chapter && state.chapter ? ` to ${state.chapter}` : ''}.`) :
        result(targetError ? 'not_found' : 'failed',targetError || `Couldn’t open ${item.entry.title}.`)
    }

    if (name === 'navigate_reader' && args.target === 'chapter') {
      if (!active || view.hidden) return result('not_found','Open a book first.')
      const matches = chapterTarget(active.contents,String(args.value || ''))
      if (matches.length !== 1) return result(matches.length ? 'needs_choice' : 'not_found',matches.length ?
        'Several sections have that chapter number. Say the part or heading.' : 'I couldn’t find that chapter.',
        {contents:(matches.length ? matches : active.contents).slice(0,25).map(c=>({id:`chapter:${c.startIndex}`,title:c.title,level:c.level}))})
      assistantWasPlaying = false
      picker = false
      await seek(matches[0].startIndex)
      return result('applied',`Opened ${matches[0].title}.`)
    }

    if (name === 'set_playback') {
      if (!active || view.hidden) return result('not_found','Open a book first.')
      const messages:string[] = []
      if (typeof args.wpm === 'number' && Number.isInteger(args.wpm)) {
        readerEdits++
        if (args.playing === false) assistantWasPlaying = false
        const applied = await readerControl({action:'speed',value:String(args.wpm)},glasses)
        messages.push(applied.message)
      }
      signal.throwIfAborted()
      if (typeof args.playing === 'boolean') {
        await readerControl({action:args.playing ? 'play' : 'pause',value:''},glasses)
        const playing = playlist
        if (playing !== args.playing) return result('failed','Playback did not change.')
        messages.push(playing ? 'Resumed reading.' : 'Reading paused.')
      }
      return result(messages.length ? 'applied' : 'invalid_arguments',messages.join(' '))
    }

    if (name === 'set_reading_display') {
      if (typeof args.text_size === 'string' && (!active || view.hidden)) return result('not_found','Open a book first.')
      if (args.brightness !== undefined && !glasses) return result('unavailable','Reading brightness is on the glasses.')
      const messages:string[] = []
      if (typeof args.text_size === 'string') {
        const change = await readerControl({action:'text-size',value:args.text_size},glasses)
        if (change.halt) return result('unavailable',change.message)
        messages.push(change.message)
      }
      if (typeof args.brightness === 'number' && glasses && Number.isInteger(args.brightness) && args.brightness >= 1 && args.brightness <= 4) {
        readingInk = args.brightness
        write('wordperch.reading-ink',readingInk)
        await publish().catch(pauseOnError)
        messages.push(`Reading brightness is ${INK_LABELS[readingInk-1].toLowerCase()}.`)
      }
      if (typeof args.chapter_pause === 'boolean')
        messages.push((await readerControl({action:'chapter-pause',value:args.chapter_pause ? 'on':'off'},glasses)).message)
      return result(messages.length ? 'applied' : 'unavailable',messages.join(' '))
    }

    const seekActions:Record<string,string> = {next_chapter:'next-chapter',previous_chapter:'previous-chapter',next_sentence:'advance',
      previous_sentence:'rewind',start:'book-start',percent:'seek-percent',page:'go-to-page'}
    const viewActions:Record<string,[string,string?]> = {library:['library'],title:['library-view','title'],author:['library-view','author'],
      genre:['library-view','genre'],downloaded:['library-view','downloaded'],recent:['library-view','recent'],continue:['resume-book'],
      contents:['contents'],context:['browse-words'],notebook:['notebook'],note:['write-note'],quiz:['quiz-setup'],quick_menu:['headset-menu','quick-menu'],
      reading_speed:['headset-menu','reading-speed'],text_size:['headset-menu','text-size'],brightness:['headset-menu','reading-brightness'],
      voice_search:['headset-menu','voice-search'],dictate:['headset-menu','take-note'],refresh:['refresh-library'],back:['headset-back']}
    let command:ReaderVoiceAction|undefined
    if (name === 'navigate_reader' && Object.hasOwn(seekActions,String(args.target)))
      command = {action:seekActions[String(args.target)],value:String(args.value ?? '')}
    if (name === 'open_view' && Object.hasOwn(viewActions,String(args.view))) {
      const [action,value=''] = viewActions[String(args.view)]
      command = {action,value}
    }
    if (name === 'choose_item' && typeof args.choice === 'string') {
      const screen = headsetView()
      const offset = Math.floor(screen.selected / GLASSES_ROWS)*GLASSES_ROWS
      const labels = visibleChoices(screen)
      const id = /^choice:(\d+)$/.exec(args.choice)
      const local = id ? Number(id[1])-offset : choiceIndex(labels,args.choice,screen.selected-offset)
      if (local === undefined || labels[local] === undefined) return result('not_found','That choice isn’t on this screen.')
      command = {action:'headset-select',value:String(offset+local+1)}
    }
    if (name === 'scroll_view' && typeof args.steps === 'number' && Number.isInteger(args.steps) && Math.abs(args.steps) <= 12)
      command = {action:'headset-scroll',value:String(args.steps)}
    if (!command) return result('invalid_arguments')
    const controlled = await readerControl(command,glasses)
    return result(controlled.halt && !controlled.quiet ? 'failed' : 'applied',controlled.message,{quiet:controlled.quiet})
  }

  async function readerControl({action: command,value}: ReaderVoiceAction, glasses: boolean): Promise<ReaderControlResult> {
    if (command.startsWith('headset-')) return controlHeadset(command,value,glasses)
    if (command === 'library') {
      assistantWasPlaying = false
      await back('all',glasses)
      return {message:'Opened your library.',presentation:true}
    }
    if (command === 'refresh-library') {
      await reload()
      return {message:catalogIssue ? 'The gateway is unavailable. Your cached catalog is still open.' : 'Refreshed your library.'}
    }
    if (command === 'library-view') {
      if (value !== 'title' && value !== 'author' && value !== 'genre' && value !== 'recent' && value !== 'downloaded')
        return {message:'Say by title, by author, by genre, recently read, or downloaded.'}
      assistantWasPlaying = false
      await back(value === 'downloaded' || value === 'recent' ? value : 'all',glasses)
      if (glasses && value !== 'downloaded' && value !== 'recent') enterLibraryView({kind:value})
      if (!glasses && (value === 'title' || value === 'author')) {
        const sort = el<HTMLSelectElement>('shelf-sort')
        sort.value = value
        sort.dispatchEvent(new Event('change'))
      }
      if (!glasses && value === 'genre') return {message:'Your genre folders are available on the glasses.',presentation:true,halt:true}
      await publish().catch(pauseOnError)
      return {message:`Opened ${glassesLibrary([],{kind:value}).title.toLocaleLowerCase()}.`,presentation:true}
    }
    if (command === 'resume-book') {
      assistantWasPlaying = false
      const recent = viewShelf(allBooks(),'recent','recent')[0]?.book
      if (recent) await openBook(recent)
      return {message:recent ? `Opened ${recent.title}.` : 'There’s no recent book to resume.',presentation:true}
    }
    if (command === 'search-books' || command === 'open-book' || command === 'open-edition' || command === 'confirm-book') {
      assistantWasPlaying = false
      const opening = command === 'open-book' || command === 'confirm-book'
      if (!value) return {message:'Which book or author should I look for?',presentation:true,halt:opening}
      const items = allBooks()
      const matches = matchSpokenBooks(items,command === 'confirm-book' ? value.replace(/\s+by\s+.+$/i,'') : value)
      if (command === 'open-book' || command === 'open-edition') {
        const exact = command === 'open-edition' ? items.filter(item => item.entry.id === value) : exactSpokenBooks(items,value)
        const selected = exact.length === 1 ? exact[0] : undefined
        if (!selected && command === 'open-edition') return {message:'That edition is no longer in the library. Search again?',halt:true}
        if (selected) {
          const {book,entry} = selected
          if (book && (active?.book.id !== book.id || view.hidden)) await openBook(book)
          const opened = book ? active?.book.id === book.id && !view.hidden : Boolean(await download(entry,undefined,glasses))
          return {message:opened ? `Opened ${entry.title}.` : `Couldn’t open ${entry.title}.`,presentation:Boolean(opened),halt:!opened}
        }
      }
      await back('all',glasses)
      enterLibraryView({kind:'search',query:value})
      searchQuery = value
      const search = el<HTMLInputElement>('search')
      search.value = value
      drawShelf()
      await publish().catch(pauseOnError)
      if (opening && matches.length) {
        const candidates = matches.slice(0,3).map(({entry}) => ({id:entry.id,title:entry.title,author:entry.author,label:entry.author ? `${entry.title} by ${entry.author}` : entry.title}))
        const choices = candidates.map(c => c.label)
        return {message:choices.length === 1 ? `Did you mean ${choices[0]}?` : `I found ${choices.join(', ')}. Which book should I open?`,
          candidates,presentation:true,halt:true,clarifyBook:true}
      }
      return {message:matches.length ? `Found ${matches.length} ${matches.length === 1 ? 'book' : 'books'} for ${value}.` : `No books found for ${value}.`,
        presentation:true,halt:opening,clarifyBook:opening}
    }
    if (command === 'notebook' || command === 'write-note') {
      assistantWasPlaying = false
      if (command === 'write-note' && (!active || view.hidden)) return {message:'Open a book before taking a note.',halt:true}
      await notebook.open(command === 'notebook' ? 'list' : 'compose',!glasses,!active || view.hidden)
      return {message:command === 'notebook' ? 'Opened your notebook.' : 'Opened a note for this passage.',presentation:true}
    }
    if (command === 'chapter-pause') {
      if (value !== 'on' && value !== 'off') return {message:'Say whether to turn chapter pauses on or off.'}
      stopAtChapter.checked = value === 'on'
      write('wordperch.pause-at-chapter',stopAtChapter.checked)
      return {message:stopAtChapter.checked ? 'I’ll pause at the end of each chapter.' : 'I’ll keep reading across chapters.',presentation:true}
    }
    if (!active || view.hidden) return {message:'Open a book first.',halt:true}
    if (command === 'quiz-setup') {
      assistantWasPlaying = false
      await action('quiz',glasses)
      return {message:'Opened the chapter quiz options.',presentation:true}
    }
    if (command === 'browse-words') {
      assistantWasPlaying = false
      if (glasses) await action('browse',true)
      else { stop(); draw(true) }
      return {message:'Opened the passage at your reading position.',presentation:true}
    }
    if (command === 'contents') {
      assistantWasPlaying = false
      await action('chapters',glasses)
      return {message:'Opened the chapter list.',presentation:true}
    }
    if (command === 'go-to-chapter' || command === 'next-chapter' || command === 'previous-chapter') {
      const label = value.replace(/^chapter\s+/i,'').trim()
      const chapters = active.chapters.filter(ch => !ch.frontMatter)
      const position = active.reader.getState().index
      const chapter = chapterAt(active.chapters,position)
      let target
      if (command === 'next-chapter') target = chapters.find(ch => ch.startIndex > position)
      else if (command === 'previous-chapter') target = chapters.filter(ch => ch.startIndex < (chapter?.startIndex ?? position)).at(-1)
      else if (/^\d+$/.test(label)) {
        const number = Number(label)
        const named = active.contents.filter(ch => chapterNumber(ch.title) === number)
        if (named.length > 1) return {message:`This book has more than one chapter ${number}. Say the part or chapter title.`,halt:true}
        target = named[0] ?? chapters[number - 1]
      }
      else {
        const named = active.contents.filter(ch => ch.title.toLocaleLowerCase().includes(label.toLocaleLowerCase()))
        if (label && named.length === 1) target = named[0]
      }
      if (!target) return {message:command === 'go-to-chapter' ? 'I couldn’t find that chapter. Which chapter should I open?' : 'There’s no chapter in that direction.',halt:true}
      assistantWasPlaying = false
      picker = false
      await seek(target.startIndex)
      return {message:`Opened ${target.title}.`,presentation:true}
    }
    if (command === 'book-start' || command === 'seek-percent' || command === 'go-to-page') {
      const state = active.reader.getState()
      let target = firstReadableChapter(active.chapters)?.startIndex ?? 0
      let message = 'Moved to the beginning of the book.'
      if (command === 'seek-percent') {
        const percent = Number(value)
        if (!/^\d{1,3}$/.test(value) || percent > 100) return {message:'Choose a percentage from zero to 100.',halt:true}
        target = Math.min(state.totalWords - 1,Math.round(state.totalWords * percent / 100))
        message = `Moved to ${percent} percent of the book.`
      }
      if (command === 'go-to-page') {
        const index = Number(value)
        const chapter = chapterAt(active.chapters,state.index)
        const firstPage = pageAt(active.pages,chapter?.startIndex ?? 0)
        const page = active.pages[firstPage + index - 1]
        if (!Number.isInteger(index) || index < 1 || page?.number !== index) return {message:'That page is outside this chapter.',halt:true}
        target = page.start
        message = `Opened page ${index} of this chapter.`
      }
      assistantWasPlaying = false
      picker = false
      await seek(target)
      return {message,presentation:true}
    }
    if (command === 'speed') {
      if (value === 'current') return {message:`${active.reader.getState().wpm} words per minute.`,presentation:true}
      if (!/^[+-]?\d{1,4}$/.test(value)) return {message:'What reading speed, in words per minute?'}
      const state = active.reader.getState()
      const speed = /^[+-]/.test(value) ? state.wpm + Number(value) : Number(value)
      const next = active.reader.actions.setWpm(speed)
      if (assistantWasPlaying) {active.reader.actions.resume();playlist = true}
      await publishReaderChange()
      return {message:`${next.wpm} words per minute.`,presentation:true}
    }
    if (command === 'text-size' && glasses) {
      const size = Number(value)
      if (value === 'larger' || value === 'smaller') changeWordSize(value === 'larger' ? 1 : -1)
      else if (value==='system' || READING_SIZES.includes(size as WordSize)) {
        glassesWordSize = value==='system'?'system':size as WordSize
        write(GLASSES_WORD_SIZE_PREF,glassesWordSize)
      } else return {message:'Say larger or smaller to adjust the glasses text.',halt:true}
      if (assistantWasPlaying) {active.reader.actions.resume();playlist = true}
      await publishReaderChange()
      return {message:`Glasses text is set to ${sizeLabel()}.`,presentation:true}
    }
    if (command === 'text-size') {
      const pixels = Number(value)
      if (value === 'larger' || value === 'smaller') resizeText(value === 'larger' ? 1 : -1)
      else if (pixels >= 16 && pixels <= 28) resizeText(Math.round((pixels - 20) / 2) - fontScale)
      else return {message:'Say larger, smaller, or a size from 16 to 28 pixels.',halt:true}
      return {message:`Text size is ${20 + fontScale * 2} pixels.`,presentation:true}
    }
    if (command === 'progress') {
      const state = active.reader.getState()
      const chapter = chapterAt(active.chapters,state.index)
      const remaining = Math.max(0,state.totalWords - state.index)
      const chapterRemaining = chapter ? Math.max(0,chapter.startIndex + chapter.wordCount - state.index) : 0
      const chapterTime = chapter && chapterRemaining ? ` ${duration(chapterRemaining,state.wpm)} left in this chapter.` : ''
      return {message:`You’re ${Math.round(state.progress * 100)} percent through ${active.book.title}. ${duration(remaining,state.wpm)} left in the book.${chapterTime}`}
    }
    if (command === 'play' || command === 'pause') {
      picker = false
      assistantWasPlaying = command === 'play'
      if (command === 'play' && !playlist) await action('toggle',glasses)
      if (command === 'pause') await action('pause',glasses)
      return {message:command === 'play' ? 'Resumed reading.' : 'Reading paused.',presentation:true}
    }
    if (command === 'rewind' || command === 'advance') {
      assistantWasPlaying = false
      stop()
      picker = false
      if (command === 'rewind') active.reader.actions.rewindSentence()
      else active.reader.actions.nextSentence()
      await publishReaderChange()
      return {message:command === 'rewind' ? 'Went back one sentence.' : 'Moved to the next sentence.',presentation:true}
    }
    return {message:'That control is unavailable on this screen.',halt:true}
  }

  function headsetView(): HeadsetView {
    if(quickPage)return {title:quickFrame()!.word,choices:quickRows().map(([label])=>label),selected:quickIndex}
    const overlay = notebook.headsetView()
    if (overlay) return overlay
    if(editionPreview && !downloading)return {title:editionPreview.item.entry.title,choices:[editionPreview.item.book?'Continue reading':'Download and open'],selected:0,description:editionPreview.item.entry.author}
    if (failedDownload) return {title:'Download paused',choices:['Retry download'],selected:0}
    if (downloading) return {title:'Downloading book',choices:['Cancel download'],selected:0}
    if (adjustment) {
      const size = adjustment.kind === 'text-size'
      if(adjustment.kind==='reading-brightness')return {title:'Reading brightness',choices:['Done'],selected:0,description:INK_LABELS[readingInk-1]}
      return {title:size ? 'Text size' : 'Reading speed',choices:['Done'],selected:0,
        description:size ? sizeLabel() : `${active?.reader.getState().wpm ?? defaultGlassesWpm} words per minute.`}
    }
    if (resumeStatus) return {title:'Resume reading',choices:[resumeStatus === 'empty' ? 'Open library' : 'Retry'],selected:0}
    if (pickerMode === 'chapters' && picker && active)
      return {title:'Contents',choices:active.contents.map(chapter => chapter.title),selected:pickerIndex}
    if (pickerMode === 'words' && picker && active) {
      const frame = browseWords(active.book.text,active.words.tokens,pickerIndex)
      return {title:'Browse words',choices:['Read here'],selected:0,description:
        [frame.passage.before,'Focused word: '+frame.word,frame.passage.after].filter(Boolean).join(' ')}
    }
    if (picker || !active) {
      const shelf = glassesShelf()
      return {title:shelf.title,choices:shelf.rows.map(row => row.label),selected:pickerIndex}
    }
    const state = active.reader.getState()
    const chapter = chapterAt(active.chapters,state.index)
    return {title:'Reader',choices:[],selected:0,description:playlist ? 'Reading word: '+(state.frame.current || '') :
      [active.book.title,chapter?.title,'Paused at '+(state.frame.current || ''),state.wpm+' WPM'].filter(Boolean).join('. ')}
  }

  async function controlHeadset(command: string, value: string, glasses: boolean): Promise<ReaderControlResult> {
    if (!glasses || !output) return {message:'This control is for the connected glasses.',halt:true}
    const screen = headsetView()
    if (command === 'headset-where') {
      const choices = visibleChoices(screen)
      const options = choices.length ? `You can choose ${choices.map(label => label.slice(0,100)).join(', ')}.` :
        screen.title === 'Reader' ? 'You can change chapters, adjust speed or text size, open library, dictate a note, or start a quiz.' : ''
      const message = [`${screen.title}.`,screen.description?.slice(0,420),options].filter(Boolean).join(' ')
      return {message,presentation:true}
    }
    startupInteraction = true
    if (command === 'headset-back') {
      if(await quickBack())return {message:'Went back.',presentation:true}
      if (await notebook.backForHeadset()) return {message:'Went back.',presentation:true}
      if (libraryParent()) await publish()
      else if (adjustment || downloading) await action('toggle',true)
      else if (active && picker) await action('resume-book',true)
      else await back('all',true)
      return {message:'Went back.',presentation:true}
    }
    if (command === 'headset-menu') {
      const item = HEADSET_MENU.find(entry => entry.action === value || entry.label.toLowerCase() === value.toLowerCase())
      const event = value === 'exit' ? 'exit' : item?.action
      if (!event || event === 'assistant' || !headsetInput) return {message:'That menu item is unavailable.',halt:true}
      if (!await headsetInput(event)) return {message:'The glasses disconnected.',halt:true}
      if (event === 'take-note' || event === 'voice-search') return {message:event === 'take-note' ? 'Started dictation.' : 'Started voice search.',
        presentation:true,quiet:true,halt:true}
      return {message:item ? `Opened ${item.label}.` : 'Closed Wordperch.',presentation:true}
    }
    if (command === 'headset-scroll') {
      const steps = Number(value)
      if (!Number.isInteger(steps) || !steps) return {message:'Which direction should I scroll?',halt:true}
      if (!await scrollHeadset(steps)) for (let i = 0; i < Math.min(12,Math.abs(steps)); i++) await action(steps < 0 ? 'rewind' : 'advance',true)
      return {message:`Scrolled ${steps < 0 ? 'up' : 'down'}.`,presentation:true}
    }
    if (command === 'headset-select') {
      if (!screen.choices.length && !value) {
        await action('toggle',true)
        return {message:playlist ? 'Resumed reading.' : 'Paused.',presentation:true}
      }
      const index = choiceIndex(screen.choices,value,screen.selected)
      if (index === undefined) {
        const choices = visibleChoices(screen)
        return {message:choices.length ? `Which item? I can see ${choices.join(', ')}.` : 'There are no choices on this screen.',
          presentation:true,halt:true,clarifySelection:Boolean(choices.length)}
      }
      const label = screen.choices[index]
      if(quickPage){await quickSelect(index);return {message:'Selected '+label+'.',presentation:true}}
      if (await notebook.chooseForHeadset(index)) return {message:notebook.feedbackForHeadset() ?? `Selected ${label}.`,presentation:true}
      if (picker && pickerMode === 'library' && !adjustment && !downloading && !editionPreview) {
        const row = glassesShelf().rows[index]
        if (row?.book) {
          if (row.book.book) await openBook(row.book.book)
          else if (!await download(row.book.entry,undefined,true)) return {message:`Couldn’t open ${label}.`,halt:true}
          return {message:`Opened ${label}.`,presentation:true}
        }
      }
      if (picker && pickerMode !== 'words' && !adjustment && !downloading) pickerIndex = index
      await action('toggle',true)
      return {message:`Selected ${label}.`,presentation:true}
    }
    return {message:'That control is unavailable.',halt:true}
  }
  function startNextChapter() {
    if (!active) return
    const {index,totalWords} = active.reader.getState()
    localStorage.removeItem('wordperch.chapter-stop')
    if (index + 1 < totalWords) {
      active.reader.actions.jumpTo(index + 1)
      active.reader.actions.resume()
      playlist = true
    } else {
      active.reader.actions.resume()
      active.reader.tick()
      stop()
    }
    void publishReaderChange()
  }
  const notebook = readerNotebook({
    gateway: () => gateway ?? (profile ? new Gateway(profile) : null),
    agentName: () => agentName,
    context: assistantContext,
    review: glasses => { openReadingAssistant(glasses,true) },
    visual: (glasses,kind) => {
      if (openReadingAssistant(glasses,false))
        void readingAssistant.turn(kind === 'recap' ? 'Recap the full chapter on the TV' : 'Show characters from the full chapter on the TV',undefined,undefined,true)
    },
    pause() { readerEdits++; stop(); draw(); saveInBackground() },
    show() { void publish().catch(pauseOnError) },
    async seek(char, note) {
      if (note && (active?.book.edition || active?.book.id) !== note.edition) {
        const available = [...books,...await library.list()]
        const book = available.find(b => (b.edition || b.id) === note.edition || matchesBookId(b,note.edition))
        if (!book) throw new Error('Download this edition from your library to return to the passage.')
        await openBook(book)
      }
      if (!active) return
      const index=active.words.tokens.findIndex(t => t.end > char)
      if(index>=0)await seek(index)
    },
    next: startNextChapter,
    glasses: () => Boolean(output),
  })
  const getBook = (id: string) => books.find(book => book.kavitaId === id && book.source === gateway?.url) ??
    (launchCopy?.kavitaId === id && launchCopy.source === gateway?.url ? launchCopy : undefined)

  function updateFont() {
    const size = 20 + fontScale * 2
    article.style.fontSize = `${size / 16}rem`
    el('font-value').textContent = `${Math.round(size / 20 * 100)}%`
    el<HTMLButtonElement>('font-smaller').disabled = fontScale <= -2
    el<HTMLButtonElement>('font-larger').disabled = fontScale >= 4
  }
  updateFont()

  function fitPages() {
    if (!active || view.hidden || !view.clientHeight) return
    const style = getComputedStyle(article)
    const font = parseFloat(style.fontSize)
    const line = parseFloat(style.lineHeight)
    const height = view.clientHeight - el('reader-toggle').offsetHeight - parseFloat(style.paddingTop) - parseFloat(style.paddingBottom)
    const width = article.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight)
    const lines = Math.max(1, Math.floor(height / line) - 2)
    const words = Math.floor(lines * Math.min(width / font, 29) / 2.8)
    const next = Math.max(25, Math.min(PAGE_WORDS, words))
    if (next === pageWords) return
    pageWords = next
    const {book, words: {tokens}, chapters: sections} = active
    active.pages = paginate(book.text, tokens, sections, pageWords)
    pageKey = ''
    viewPage(true)
  }
  if (typeof ResizeObserver !== 'undefined') new ResizeObserver(fitPages).observe(view)

  type SavedCover = {blob: Blob; checkedAt: number; revision?: string}
  const coverRequests = new Map<string, Promise<SavedCover>>()
  const coverHandles = new Set<string>()
  function showCover(image: HTMLImageElement, blob: Blob) {
    if (!image.isConnected || !blob.size) return
    const handle = URL.createObjectURL(blob)
    coverHandles.add(handle)
    const release = () => { URL.revokeObjectURL(handle); coverHandles.delete(handle) }
    image.onload = () => { release(); image.hidden = false }
    image.onerror = () => { release(); image.hidden = true }
    image.src = handle
  }

  function fetchCover(server:Gateway, entry:CatalogEntry) {
    const key = `cover:${server.url}:${entry.id}`
    const pending = coverRequests.get(key)
    if (pending) return pending
    const request = server.cover(entry.id).then(async blob => {
      if (!blob.size || !/^image\/(jpeg|png|gif|webp|avif)$/.test(blob.type)) throw new Error('Invalid book cover')
      const result = {blob, checkedAt: Date.now(), revision: entry.coverRevision}
      await cached.write(key, result).catch(() => {})
      return result
    })
    coverRequests.set(key, request)
    const release = () => { if (coverRequests.get(key) === request) coverRequests.delete(key) }
    void request.then(release, release)
    return request
  }

  async function cover(image: HTMLImageElement, entry: CatalogEntry, book?: Book) {
    const server = gateway
    const source = (entry.cover ? server?.url : undefined) ?? book?.source
    const id = entry.cover ? entry.id : book?.kavitaId ?? entry.id
    if (book?.cover instanceof Blob) showCover(image, book.cover)
    if (!source) return
    const key = `cover:${source}:${id}`
    const stored = await cached.read<SavedCover | Blob>(key).catch(() => undefined)
    if (stored instanceof Blob) showCover(image, stored)
    else if (stored?.blob instanceof Blob) showCover(image, stored.blob)
    if (!server || server.url !== source || !entry.cover || !navigator.onLine) return
    if (stored && !(stored instanceof Blob) && stored.revision === entry.coverRevision &&
      Date.now() - stored.checkedAt < 24 * 60 * 60 * 1000) return
    try {
      const updated = await fetchCover(server,entry)
      if (gateway === server) showCover(image, updated.blob)
    } catch { /* The existing cover or title remains available offline. */ }
  }

  async function loadJacket(entry:CatalogEntry,book?:Book){
    const server = gateway
    const source = (entry.cover ? server?.url : undefined) ?? book?.source
    const id = entry.cover ? entry.id : book?.kavitaId ?? entry.id
    const saved = source ? await cached.read<SavedCover|Blob>(`cover:${source}:${id}`).catch(()=>undefined) : undefined
    for (const blob of [book?.cover,saved instanceof Blob ? saved : saved?.blob]) {
      if (blob?.size) {
        const jacket = await jacketImage(blob,96,144).catch(()=>undefined)
        if (jacket) return jacket
      }
    }
    if (entry.cover && server && gateway === server && navigator.onLine) {
      const {blob} = await fetchCover(server,entry)
      return jacketImage(blob,96,144)
    }
  }
  async function jacketImage(blob:Blob,width:number,height:number){
    const image=new Image(),url=URL.createObjectURL(blob)
    try{
      image.src=url;await image.decode()
      const canvas=document.createElement('canvas');canvas.width=width;canvas.height=height
      const ctx=canvas.getContext('2d')!;ctx.fillStyle='black';ctx.fillRect(0,0,width,height)
      const scale=Math.min(width/image.naturalWidth,height/image.naturalHeight)
      const w=image.naturalWidth*scale,h=image.naturalHeight*scale
      ctx.drawImage(image,(width-w)/2,(height-h)/2,w,h)
      return canvas.toDataURL('image/png')
    }finally{URL.revokeObjectURL(url)}
  }

  let coverObserver: IntersectionObserver | null = null
  const allBooks = () => shelfItems(catalog, books, gateway?.url)
  const glassesShelf = () => {
    const shelf=glassesLibrary(allBooks(),libraryView)
    const choices=libraryView.kind==='search'?readingAssistant.bookChoices():undefined
    if(choices?.length){
      const rows=choices.flatMap(choice=>{
        const row=shelf.rows.find(row=>row.book?.entry.id===choice.id)
        return row?[{...row,label:choice.label}]:[]
      })
      return {...shelf,title:'Which edition?',rows}
    }
    return shelf
  }
  function enterLibraryView(view: LibraryView) {
    libraryTrail.push({view:libraryView,index:pickerIndex})
    libraryView = view
    pickerIndex = 0
  }
  function libraryParent() {
    if(editionPreview){editionPreview=undefined;return true}
    if (!picker || pickerMode !== 'library' || libraryView.kind === 'home') return false
    const previous = libraryTrail.pop()
    libraryView = previous?.view ?? {kind:'home'}
    pickerIndex = previous?.index ?? 0
    return true
  }

  function drawShelf() {
    coverObserver?.disconnect()
    for (const handle of coverHandles) URL.revokeObjectURL(handle)
    coverHandles.clear()
    const cards = el('books')
    const shelfVersion = ++bookCardsVersion
    const query = searchQuery.trim()
    const items = allBooks()
    const visible = viewShelf(items, shelfScope, shelfSort, query)
    const count = visible.length
    el('refresh').hidden = !gateway
    el('book-count').textContent = `${count} ${count === 1 ? 'book' : 'books'}`
    el<HTMLSelectElement>('shelf-sort').value = shelfSort
    el<HTMLSelectElement>('shelf-sort').hidden = shelfScope === 'recent'
    for (const button of el('shelf-scopes').querySelectorAll('button')) {
      button.setAttribute('aria-pressed', String(button.dataset.scope === shelfScope))
    }
    el('shelf-layout-label').textContent = shelfLayout === 'grid' ? 'List' : 'Covers'
    el('shelf-layout').setAttribute('aria-label', shelfLayout === 'grid' ? 'Switch to list view' : 'Switch to cover grid')
    cards.dataset.layout = shelfLayout
    const continued = el('continue')
    continued.replaceChildren()
    const featured = !query && shelfScope === 'all' ? viewShelf(items, 'recent', 'recent')[0] : undefined
    const lastBook = featured?.book
    continued.hidden = !lastBook
    if (featured && lastBook) {
      const button = node('button', 'continue-card')
      const copy = node('section', 'continue-copy')
      const progress = lastBook.progress.complete ? 100 : Math.floor(100 * lastBook.progress.index / Math.max(1, lastBook.totalWords))
      copy.append(node('small', '', 'Continue reading'), node('strong', '', lastBook.title))
      if (lastBook.author) copy.append(node('span', 'continue-author', lastBook.author))
      const track = node('progress', 'continue-progress')
      track.max = 100
      track.value = progress
      track.setAttribute('aria-label', 'Book progress')
      const art = node('figure', 'cover continue-cover')
      const image = node('img', '')
      image.hidden = true
      image.alt = ''
      art.append(image, node('span', '', lastBook.title))
      copy.append(track, node('small', 'continue-count', progress === 100 ? 'Finished' : `${progress}% read`))
      button.append(art, copy)
      button.onclick = () => void openBook(lastBook)
      continued.append(button)
      void cover(image, featured.entry, lastBook)
    }
    cards.replaceChildren()
    if (!visible.length) {
      cards.append(node('p', 'empty', query ? 'No matching books.' : shelfScope === 'recent' ? 'Books you open appear here.' :
        shelfScope === 'downloaded' ? 'Books you download appear here.' : gateway ? 'No books in this view.' : 'Connect a library or import an EPUB.'))
    }
    const coverEntries = new Map<Element, {entry: CatalogEntry; book?: Book; image: HTMLImageElement}>()
    coverObserver = typeof IntersectionObserver === 'undefined' ? null : new IntersectionObserver(items => {
      for (const item of items) {
        if (!item.isIntersecting) continue
        coverObserver?.unobserve(item.target)
        const coverEntry = coverEntries.get(item.target)
        coverEntries.delete(item.target)
        if (coverEntry && shelfVersion === bookCardsVersion) void cover(coverEntry.image, coverEntry.entry, coverEntry.book)
      }
    }, {rootMargin: '180px'})
    for (const item of visible) {
      if (item === featured) continue
      const {entry, book} = item
      const card = node('button', 'book-card')
      const art = node('figure', 'cover')
      const image = node('img', '')
      image.hidden = true
      image.alt = ''
      image.dataset.id = entry.id
      art.append(image, node('span', '', entry.title))
      const info = node('section', 'book-info')
      info.append(node('strong', '', entry.title))
      if (entry.author) info.append(node('span', 'author', entry.author))
      const percent = book ? Math.floor(100 * book.progress.index / Math.max(1, book.totalWords)) : 0
      const status = book?.progress.complete ? 'Finished' : percent ? `${percent}% read · Downloaded` : book ? 'Downloaded' : 'Ready to download'
      info.append(node('small', 'availability', status))
      card.append(art, info)
      card.onclick = () => void (book ? openBook(book) : download(entry, card))
      cards.append(card)
      if (entry.cover || book?.cover || book?.source) {
        if (coverObserver) {
          coverEntries.set(art, {entry, book, image})
          coverObserver.observe(art)
        } else void cover(image, entry, book)
      }
    }
  }

  async function reconcilePendingBooks() {
    if (reconcilingBooks) return
    reconcilingBooks = true
    try {
      const candidates = new Map(pendingBooks(gateway?.url).map(book => [book.id,book]))
      for (const saved of sessionPending.values()) if (saved.source === gateway?.url) candidates.set(saved.id,saved)
      for (const pending of candidates.values()) {
        await library.add(pending)
        if (pending.kavitaId) void gateway?.finishBookTransfer({id:pending.kavitaId,title:pending.title,author:pending.author,cover:Boolean(pending.cover)})
        forgetPendingBook(pending)
        sessionPending.delete(pending.id)
      }
    } catch { /* The independent copy survives until IndexedDB commits. */ }
    finally { reconcilingBooks = false }
  }

  async function loadBooks() {
    await reconcilePendingBooks()
    const saved = await library.list()
    // Preserve in-memory progress while a slow IndexedDB request catches up.
    const current = new Map(books.map(book => [book.id, book]))
    books = saved.map(book => {
      const live = current.get(book.id)
      return live && live.edition === book.edition && live.updatedAt > book.updatedAt ? live : book
    })
    const currentBook = active?.book
    if (currentBook && !books.some(book => matchesBookId(book, currentBook.id))) books.push(currentBook)
    drawShelf()
  }

  function rememberCatalog(url: string, entries: CatalogEntry[]) {
    if (canUseHeadset) {
      try { write(catalogKey(url), entries) } catch { /* IndexedDB retains the catalogue. */ }
    }
  }

  function replaceCatalog(entries: CatalogEntry[]) {
    const selected = picker && pickerMode === 'library' ? glassesShelf().rows[pickerIndex]?.key : undefined
    catalog = entries
    if (selected) {
      const index = glassesShelf().rows.findIndex(row => row.key === selected)
      if (index >= 0) pickerIndex = index
    }
  }

  async function loadCatalogCache() {
    const server = gateway
    if (!server) return
    const original = catalog
    const stored = await cached.read<CatalogEntry[]>(catalogKey(server.url))
    if (gateway !== server || catalog !== original || !stored) return
    replaceCatalog(stored)
    rememberCatalog(server.url, stored)
    drawShelf()
    if (output && (!active || picker)) void publish().catch(() => {})
  }

  function retrySync() {
    if (!gateway || syncRetry !== undefined || (document.hidden && usedHeadset && !output)) return
    syncRetry = window.setTimeout(() => {
      syncRetry = undefined
      if (!document.hidden || !usedHeadset || output) void refreshCatalog()
    }, retryMs)
    retryMs = Math.min(60000, retryMs * 2)
  }

  function refreshCatalog() {
    const server = gateway
    if (!server) return Promise.resolve()
    if (catalogRequest?.server === server) return catalogRequest.promise
    if (syncRetry !== undefined) window.clearTimeout(syncRetry)
    syncRetry = undefined
    const promise = updateCatalog(server).finally(() => {
      if (catalogRequest?.promise === promise) catalogRequest = undefined
    })
    catalogRequest = {server, promise}
    return promise
  }

  function refreshIfStale() {
    if (catalogIssue || Date.now() - lastCatalogSync >= 60000) void refreshCatalog()
    else void flush().catch(() => {})
  }

  async function updateCatalog(server: Gateway) {
    if (!catalog.length && !books.length) el('shelf-status').textContent = 'Loading library…'
    try {
      const list = await server.library()
      if (gateway !== server) return
      replaceCatalog(list)
      lastCatalogSync = Date.now()
      catalogIssue = false
      rememberCatalog(server.url, list)
      void cached.write(catalogKey(server.url), list).catch(() => {})
      el('shelf-status').textContent = ''
      drawShelf()
      if (output && (!active || picker)) void publish().catch(() => {})
      if (output && resumeStatus === 'unavailable') void restoreRecentBook()
      void flush().catch(() => {})
    } catch (error) {
      if (gateway !== server) return
      catalogIssue = true
      el('shelf-status').textContent = error instanceof GatewayError && (error.status === 401 || error.status === 403)
        ? error.message : 'The library is unavailable. Downloaded books are ready to read.'
      if (output && (!active || picker)) void publish().catch(() => {})
      retrySync()
    }
  }

  async function reload() {
    void loadBooks().catch(() => {})
    void loadCatalogCache().catch(() => {})
    await refreshCatalog()
  }

  async function download(entry: CatalogEntry, button?: HTMLButtonElement, glasses = false, resume?: Locator, commit?: (book:Book)=>Promise<boolean>): Promise<Book | undefined> {
    const server = gateway
    if (downloadJob || !server) return
    const job = new AbortController()
    downloadJob = job
    failedDownload = undefined
    if (button) button.disabled = true
    const preview = editionPreview?.item.entry.id===entry.id ? editionPreview : undefined
    let editionJacket = preview?.jacket
    if(glasses && !resume) {
      try {write('wordperch.open-transfer',{source:server.url,entry,since:Date.now()})} catch {}
    }
    diag.mark('gateway.download-start')
    let stage = 'Checking offline copy'
    let received = 0, total = 0
    let lastFrame = ''
    let lastPaint = 0
    let phaseStart = Date.now()
    const bytes = (size: number) => size >= 1048576 ? (size / 1048576).toFixed(1) + ' MiB' : Math.floor(size / 1024) + ' KiB'
    let painting=false, dirty=false
    async function paint(){
      dirty=true
      if(painting)return
      painting=true
      try{
        while(dirty && downloadJob===job && !job.signal.aborted){
          dirty=false
          await publish()
        }
      }catch { /* The job outlives a disconnected display. */ }
      finally{painting=false}
    }
    function showProgress() {
      if (downloadJob !== job || job.signal.aborted) return Promise.resolve()
      const elapsed = Math.floor((Date.now() - phaseStart) / 1000)
      downloadStatus = {phase:stage,received,total:total || undefined}
      const transferring = stage === 'Downloading'
      const percent = transferring && total ? Math.floor(100 * received / total) : undefined
      const heading = percent === undefined ? stage : `Downloading ${percent}%`
      const amount = transferring ? total ? `${bytes(received)} of ${bytes(total)}` : `${bytes(received)} received` : ''
      const detail = amount || (elapsed >= 1 ? `${elapsed}s elapsed` : '')
      const key = heading + detail + Boolean(editionJacket)
      if (key === lastFrame) return Promise.resolve()
      lastFrame = key
      lastPaint = Date.now()
      el('shelf-status').textContent = [heading,detail].filter(Boolean).join(' · ')
      if (!glasses) return Promise.resolve()
      downloading = {word:heading,lines:[entry.title, detail],status:'Tap to cancel',transfer:true,design:{kind:'transfer',scope:'Opening book',title:entry.title,phase:stage,detail,progress:percent,foot:'Tap to cancel',jacket:editionJacket}}
      void paint()
    }
    function changeStage(next: string) {
      stage = next
      diag.mark('gateway.download-phase',{phase:next.toLowerCase().replaceAll(' ','-'),bytes:received})
      phaseStart = Date.now()
      return showProgress()
    }
    const clock = window.setInterval(() => { void showProgress() },650)
    if (glasses && !editionJacket) {
      void (preview?.art ?? loadJacket(entry)).then(jacket=>{
        if (!jacket || downloadJob !== job || job.signal.aborted) return
        editionJacket = jacket
        return showProgress()
      }).catch(()=>{})
    }
    try {
      await showProgress()
      const id = kavitaBookId(server.url, entry.id)
      let book = getBook(entry.id)
      if (!book) {
        let wait: number | undefined
        try {
          book = await Promise.race([library.get(id).catch(() => undefined),
            new Promise<undefined>(resolve => { wait = window.setTimeout(resolve, 300) })])
        } finally { if (wait !== undefined) window.clearTimeout(wait) }
      }
      if (job.signal.aborted || gateway !== server || (resume && startupInteraction)) return
      if (!book) {
        await changeStage('Requesting book')
        const input = await server.book(entry, job.signal, (count,length) => {
          received = count
          total = length
          if (stage !== 'Downloading') void changeStage('Downloading')
          else if (Date.now() - lastPaint >= 550) void showProgress()
        }, async () => { await showProgress(); await changeStage('Preparing chapters') })
        if (job.signal.aborted || gateway !== server || (resume && startupInteraction)) return
        await changeStage('Saving offline copy')
        if (job.signal.aborted) return
        try {
          book = await library.add(input)
          void server.finishBookTransfer(entry)
        } catch (error) {
          if (!isInterruptedStorage(error)) throw error
          book = bookFromInput(id,input)
          sessionPending.set(id,book)
          // Write the cold-launch copy before handing the verified book to the reader.
          writeLaunchBook(book)
          try { await keepPendingBook(book) }
          catch { /* The reader and the compact launch copy still hold this title. */ }
        }
        if (job.signal.aborted || gateway !== server || (resume && startupInteraction)) return
      }
      await changeStage('Opening reader')
      if (job.signal.aborted || gateway !== server || (resume && startupInteraction)) return
      downloadJob = undefined
      downloading = undefined
      el('shelf-status').textContent = ''
      downloadStatus = undefined
      if (commit) {
        if (!await commit(book)) { await publish().catch(pauseOnError); return }
      } else await openBook(resume ? bookWithLocator(book, resume) : book,undefined,!resume)
      diag.mark('gateway.download-opened',{bytes:received})
      return book
    } catch (error) {
      if (job.signal.aborted || gateway !== server) return
      diag.mark('gateway.download-failed',{phase:stage.toLowerCase().replaceAll(' ','-'),bytes:received,code:error instanceof Error?error.name:undefined})
      el('shelf-status').textContent = error instanceof GatewayError && error.status === 403
        ? error.message : 'Download failed. Check your connection and tap the book to try again.'
      if (glasses) {
        failedDownload = entry
        const detail = error instanceof GatewayError ? error.message : error instanceof Error && !['TypeError','TimeoutError'].includes(error.name) ? error.message : 'Reconnect to your gateway.'
        downloading = {word:'Download paused',lines:[entry.title,detail],status:'Tap to retry'}
        void publish().catch(() => {})
      }
    } finally {
      window.clearInterval(clock)
      if (downloadJob === job) {
        downloadStatus = undefined
        downloadJob = undefined
        if (!failedDownload) downloading = undefined
      }
      if (button) button.disabled = false
    }
  }

  function cancelDownload() {
    try {localStorage.removeItem('wordperch.open-transfer')} catch {}
    if (failedDownload) { failedDownload = undefined; downloading = undefined }
    if (!downloadJob) return
    downloadJob.abort()
    downloadStatus = undefined
    downloadJob = undefined
    downloading = undefined
    el('shelf-status').textContent = ''
  }

  function bookWithLocator(book: Book, position: Locator) {
    if (book.edition !== position.edition || position.savedAt <= (book.progress.savedAt ?? 0)) return book
    return {...book, progress: {snapshot: '', index: position.index, textOffset: position.textOffset, wpm: position.wpm,
      complete: Boolean(position.complete), savedAt: position.savedAt}}
  }

  async function restoreRecentBook(local?: Book) {
    if (downloadJob || failedDownload || resuming || !output || (!local && active)) return
    resuming = true
    const server = gateway
    const generation = openGeneration
    const untouched = () => output && !startupInteraction && generation === openGeneration && gateway === server
    try {
      if (!local) {
        resumeStatus = 'looking'
        await publish()
      }
      const position = await server?.recentPosition()
      if (!untouched()) return
      if (!position) {
        if (!active) resumeStatus = 'empty'
      } else {
        const checkpoint = read<{id: string; progress: BookProgress} | null>(HEADSET_CHECKPOINT, null)
        const localSavedAt = Math.max(local?.lastOpenedAt ?? 0, local?.progress.savedAt ?? 0,
          checkpoint && checkpoint.id === local?.id ? checkpoint.progress.savedAt ?? 0 : 0)
        if (local && position.savedAt <= localSavedAt) return
        const saved = getBook(position.id)
        if (saved?.edition === position.edition) {
          await openBook(bookWithLocator(saved, position),undefined,false)
          return
        }
        const entry = catalog.find(book => book.id === position.id) ??
          {id: position.id, title: position.title || 'Your last book', author: '', cover: false}
        if (await download(entry, undefined, true, position)) return
        if (!active && untouched()) resumeStatus = 'unavailable'
      }
    } catch {
      if (!active && untouched()) resumeStatus = 'unavailable'
    } finally {
      resuming = false
      if (untouched() && resumeStatus && !active) {
        if (resumeStatus === 'unavailable') retrySync()
        void publish().catch(() => {})
      }
    }
  }

  async function choosePosition(book: Book) {
    const local = book.progress
    if (!gateway || !book.kavitaId || book.source !== gateway.url) return local
    try {
      const {exact, kavita} = await gateway.position(book)
      const savedAt = Math.max(local.savedAt ?? 0, exact?.savedAt ?? 0)
      if (kavita && kavita.device !== 'FlowRead' && kavita.device !== 'Wordperch' && timestamp(kavita.timestamp) > savedAt &&
          kavita.spine !== exact?.spine) {
        const chapter = spineStarts(book).find(chapter => chapter.spineIndex === kavita.spine)
        if (chapter) return {...local, snapshot: '', index: chapter.startIndex, textOffset: undefined, complete: false, savedAt: timestamp(kavita.timestamp)}
      }
      if (exact?.edition === book.edition && exact && exact.savedAt > (local.savedAt ?? 0)) {
        return {...local, snapshot: '', index: exact.index, textOffset: exact.textOffset, wpm: exact.wpm,
          complete: Boolean(exact.complete), savedAt: exact.savedAt}
      }
    } catch { /* Use the local position while offline. */ }
    return local
  }

  let openGeneration = 0
  let readerEdits = 0
  let lastSaveIndex = -1
  const attemptedLayouts = new Set<string>()
  async function upgradeLayout(book: Book, generation: number) {
    if (book.contents || !book.kavitaId || !gateway || book.source !== gateway.url || attemptedLayouts.has(book.id)) return
    attemptedLayouts.add(book.id)
    try {
      const entry = catalog.find(candidate => candidate.id === book.kavitaId) ??
        {id: book.kavitaId, title: book.title, author: book.author, cover: false}
      const updated = await library.updateLayout(book.id, await gateway.book(entry))
      if (!updated || !active || openGeneration !== generation) return
      Object.assign(active, {book: updated, ...bookLayout(updated, active.words, pageWords)})
      pageKey = ''
      draw(true)
    } catch { attemptedLayouts.delete(book.id) }
  }
  async function openBook(book: Book, mirror?: Mirror, explicit=true, chapterIndex?:number) {
    editionPreview=undefined
    book = books.find(candidate => candidate.id !== book.id && matchesBookId(candidate, book.id)) ?? book
    if (notebook.active() && active && active.book.id !== book.id) notebook.close()
    cancelDownload()
    resumeStatus = undefined
    const generation = ++openGeneration
    stop()
    measuredPace = undefined
    adjustment = undefined
    if (active && !following && (active.book.id !== book.id || explicit)) saveInBackground()
    if (!mirror) {
      selectVisit(book,explicit)
      if(explicit)book = {...book, lastOpenedAt: visitAt}
      books = [book, ...books.filter(entry => !matchesBookId(book, entry.id))]
    }
    const headsetCheckpoint = read<{id: string; edition?: string; progress: BookProgress} | null>(HEADSET_CHECKPOINT, null)
    const state = headsetCheckpoint && matchesBookId(book, headsetCheckpoint.id) &&
      (headsetCheckpoint.edition === book.edition || (!headsetCheckpoint.edition && headsetCheckpoint.id !== book.id)) &&
      (headsetCheckpoint.progress.savedAt ?? 0) > (book.progress.savedAt ?? 0) ? headsetCheckpoint.progress : book.progress
    const words = readingWords(book.text)
    const position = chapterIndex !== undefined ? {index:chapterIndex} : mirror ?? (state.savedAt || state.index || state.textOffset !== undefined ? state :
      {index: firstReadableChapter(book.chapters)?.startIndex ?? 0})
    const index = readingIndex(words, position)
    const useDefaultSpeed = usedHeadset && !state.snapshot && !state.savedAt && !state.index && state.wpm === DEFAULT_WPM
    const reader = createReader(words, {resume: {index, wpm: mirror?.wpm ?? (useDefaultSpeed ? defaultGlassesWpm : state.wpm), paused: true,
      complete: chapterIndex === undefined && !mirror && state.complete}})
    active = {book, reader, words, ...bookLayout(book, words, pageWords)}
    following = Boolean(mirror)
    readerTools = false
    lastSaveIndex = index
    picker = false
    if (mirror) playlist = mirror.playing
    try { write(ACTIVE_BOOK, book.id) } catch { /* Keep this session open if storage is unavailable. */ }
    shelf.hidden = true
    view.hidden = false
    pageKey = ''
    fitPages()
    draw(true)
    if (!mirror) {
      const lastStop = read<{edition:string; index:number} | null>('wordperch.chapter-stop',null)
      if (stopAtChapter.checked && lastStop?.edition === (book.edition || book.id) && lastStop.index === index)
        notebook.boundary(index + 1 < words.tokens.length)
      if (canUseHeadset && (launchCopy?.id !== book.id || launchCopy.edition !== book.edition)) {
        writeLaunchBook(book)
        launchCopy = book
      }
      if(explicit)void library.markOpened(book.id).catch(() => {})
      updateDashboard()
      if(dashboardServer() && !book.kavitaId && book.cover){
        void jacketImage(book.cover,68,100).then(jacket=>{
          if(openGeneration===generation && active?.book.id===book.id){
            visitCover=jacket.split(',')[1];updateDashboard()
          }
        }).catch(()=>{})
      }
      void upgradeLayout(book, generation)
      const editsAtOpen = readerEdits
      if (chapterIndex === undefined) void choosePosition(book).then(position => {
        if (openGeneration !== generation || readerEdits !== editsAtOpen || playlist || following) return
        if ((position.savedAt ?? 0) <= (state.savedAt ?? 0)) return
        reader.actions.jumpTo(readingIndex(words, position))
        reader.actions.setWpm(position.wpm)
        reader.actions.pause()
        active!.book = {...active!.book, progress: position}
        updateDashboard()
        draw(true)
        void publish().catch(pauseOnError)
      })
      await publish().catch(pauseOnError)
    }
  }

  function viewPage(force: boolean) {
    if (!active) return
    const {book, reader, words: {tokens}, pages, headings} = active
    const {index} = reader.getState()
    const page = pages[pageAt(pages, index)]
    if (!page) return
    const {start: first, end} = page
    const key = `${book.id}:${first}:${end}`
    if (key !== pageKey) {
      const fragment = document.createDocumentFragment()
      let paragraph = headings.has(first) ? node('h2', 'book-heading') : node('p', '')
      for (let i = first; i < end; i += 1) {
        const token = tokens[i]
        const previous = tokens[i - 1]
        const between = previous ? book.text.slice(previous.end, token.start) : ''
        if (i > first && between.includes('\n')) {
          fragment.append(paragraph)
          paragraph = headings.has(i) ? node('h2', 'book-heading') : node('p', '')
        }
        if (paragraph.childNodes.length) paragraph.append(between)
        const word = node('span', 'word', token.text)
        word.dataset.index = String(i)
        word.dataset.offset = String(token.start)
        paragraph.append(word)
      }
      fragment.append(paragraph)
      article.replaceChildren(fragment)
      article.scrollTop = 0
      pageKey = key
      highlight = null
      el('page-position').textContent = `${page.number} of ${page.count} in chapter`
    }
    el<HTMLButtonElement>('previous-page').disabled = following || first === 0
    el<HTMLButtonElement>('next-page').disabled = following || end === tokens.length
    const word = article.querySelector<HTMLElement>(`[data-index="${index}"]`)
    const current = playlist || following ? word : null
    if (current !== highlight) {
      if (highlight) {
        highlight.classList.remove('current')
        highlight.textContent = highlight.textContent
      }
      highlight = current
      if (highlight) {
        highlight.classList.add('current')
        showFocus(highlight, highlight.textContent ?? '')
      }
    }
    if (word && (playlist || force)) {
      const bounds = article.getBoundingClientRect()
      const target = word.getBoundingClientRect()
      if (target.top < bounds.top + 32 || target.bottom > bounds.bottom - 32) {
        article.scrollTop += target.top - bounds.top - article.clientHeight * 0.37
      }
    }
  }

  function showFocus(element: HTMLElement, text: string) {
    const [before, letter, after] = focusParts(text)
    element.replaceChildren(before, node('strong', 'focus-letter', letter), after)
  }

  function showReaderTools(visible: boolean) {
    readerTools = visible
    el('reader-tools').hidden = !visible
    el('reader-actions').hidden = !visible
    const toggle = el('reader-toggle')
    toggle.setAttribute('aria-expanded', String(visible))
    toggle.setAttribute('aria-label', visible ? 'Hide reading controls' : 'Show reading controls')
  }

  function draw(force = false) {
    if (!active || (document.hidden && output)) return
    const {reader, book} = active
    const state = reader.getState()
    const chapter = chapterAt(active.chapters, state.index)
    const bookLeft = state.complete ? 0 : state.totalWords - state.index
    const chapterLeft = state.complete || !chapter ? 0 : chapter.startIndex + chapter.wordCount - state.index
    el('reader-title').textContent = book.title
    el('reader-chapter').textContent = chapter?.title ?? ''
    const wordMode = playlist || following
    el('playback-dock').hidden = !wordMode
    el('pause').hidden = !playlist || following
    if (wordMode) showFocus(el('playing-word'), state.frame.current ?? '')
    el('mirror-label').textContent = following ? (playlist ? 'Playing on glasses' : 'Paused on glasses') : ''
    el('end-mirror').hidden = !following
    el('play').hidden = wordMode
    el<HTMLButtonElement>('toc').disabled = following
    for (const id of ['rewind', 'advance', 'slower', 'faster', 'wpm']) el<HTMLButtonElement>(id).disabled = following
    showReaderTools(readerTools)
    if (document.activeElement !== wpm) wpm.value = String(state.wpm)
    const speedNote = el('glasses-speed-note')
    const hint = output || following
      ? state.wpm > STYLED_WPM_LIMIT ? 'Fast mode on glasses · Built-in font' : `Glasses enter fast mode above ${STYLED_WPM_LIMIT} WPM.`
      : ''
    if (speedNote.textContent !== hint) speedNote.textContent = hint
    el('chapter-progress').textContent = chapter ? `Chapter ${Math.round(100 * (1 - chapterLeft / Math.max(1, chapter.wordCount)))}% · ${duration(chapterLeft, state.wpm)} left` : ''
    el('book-progress').textContent = `Book ${Math.round(100 * (1 - bookLeft / Math.max(1, state.totalWords)))}% · ${duration(bookLeft, state.wpm)} left`
    viewPage(force)
  }

  function readingContextVisible() {
    return Boolean(picker && pickerMode === 'words' && active && !playlist &&
      !quickPage && !notebook.active() && !voiceOverlay && !adjustment && !downloading && !resumeStatus && !editionPreview)
  }

  async function scrollHeadset(delta:number){
    if ((readingAssistant.active() && !readingAssistant.presenting() && !readingContextVisible()) ||
      notebook.active() || adjustment || downloading || editionPreview || voiceOverlay) return false
    if (quickPage) quickIndex=Math.max(0,Math.min(quickRows().length-1,quickIndex+delta))
    else if (picker){
      const length=pickerMode==='words'?active?.words.tokens.length:pickerMode==='chapters'?active?.contents.length:glassesShelf().rows.length
      if(!length) return false
      pickerIndex=Math.max(0,Math.min(length-1,pickerIndex+delta))
    } else return false
    startupInteraction=true
    await publish()
    return true
  }

  function visiblePicker(): HeadsetFrame {
    if(editionPreview){
      const {item,jacket}=editionPreview, {entry,book}=item
      const label=book?'Continue reading':'Download and open'
      return {word:entry.title,lines:[entry.author],status:label,design:{kind:'edition',scope:'Library / Book',title:entry.title,
        body:entry.author,detail:entry.genres?.join(' · '),phase:book?'Saved on iPhone':'Available to download',jacket,options:[{label}]}}
    }
    if (pickerMode === 'words' && active) {
      const frame=browseWords(active.book.text,active.words.tokens,pickerIndex)
      return {...frame,design:{...frame.design,scope:active.book.title}}
    }
    const chaptersList = pickerMode === 'chapters' && active
    const library = chaptersList ? undefined : glassesShelf()
    const title = library?.title ?? 'Contents'
    const list = chaptersList && active ? active.contents.map(chapter => `${'  '.repeat(Math.min(2, chapter.level))}${chapter.title}`) :
      library!.rows.map(row => row.back ? 'Back' : row.label)
    if (!list.length) return {word:title,lines:[library?.empty||'No chapter entries'],status:'Tap to return'}
    if (library?.rows.length === 1 && library.rows[0].back) {
      pickerIndex = 0
      return {word:title,lines:[library.empty,'','› Back'],status:'Tap to go back'}
    }
    pickerIndex = Math.max(0, Math.min(list.length - 1, pickerIndex))
    const start = Math.floor(pickerIndex / GLASSES_ROWS) * GLASSES_ROWS
    const lines = list.slice(start, start + GLASSES_ROWS).map((name, i) => `${start + i === pickerIndex ? '› ' : '  '}${name}`)
    const version = library && libraryView.kind === 'home' ? APP_VERSION + ' · ' : ''
    const position = `${version}${pickerIndex + 1}/${list.length}`
    const hint = library && libraryView.kind !== 'home' ? 'Tap to select · Double tap back' : 'Scroll · Tap to open'
    return {word:title,lines,design:{scope:chaptersList?active?.book.title:'Library',title,
      options:list.map(label=>({label})),selection:pickerIndex,foot:[catalogIssue?'Offline':'',version?(APP_VERSION+' · '):'',list.length+(list.length===1?' choice':' choices'),'· Tap to choose'].filter(Boolean).join(' ')},status:`${catalogIssue && library ? 'Cached · ' : ''}${position} · ${hint}`}
  }

  function screenDesign(frame:HeadsetFrame):GlassesView {
    if(frame.passage){
      return {kind:'passage',scope:active?.book.title,title:'Read in context',context:{...frame.passage,word:frame.word},foot:'Scroll by word · Tap to read here'}
    }
    if(adjustment && !frame.lines){
      const [detail,foot]=frame.status.split('\n')
      return {kind:'setting',scope:'Reading settings',title:frame.titles,word:frame.word,size:frame.wordSize,ink:frame.ink,nativeSample:adjustment.kind!=='reading-speed',detail,foot}
    }
    const lines=frame.lines||[],first=lines.findIndex(line=>/^› |^  /.test(line))
    const options=first<0?[]:lines.slice(first).map(label=>({label:label.replace(/^(› |  )/,'')}))
    return {scope:frame.titles||'Wordperch',title:frame.word,body:(first<0?lines:lines.slice(0,first)).join(' '),
      options,selection:Math.max(0,lines.slice(Math.max(0,first)).findIndex(s=>s.startsWith('› '))),foot:frame.status}
  }
  async function publish() {
    if (!output) return
    const session = active
    const playing = playlist
    const generation = tickSequence
    const resumeFrame = resumeStatus ? {word: 'Resume reading', status: {
      looking: 'Looking for your last book', empty: 'No saved book · Tap for library', unavailable: 'Library unavailable · Tap to retry',
    }[resumeStatus]} : undefined
    const context = readingContextVisible()
    const assistantFrame = !context ? readingAssistant.frame() : undefined
    const overlay: HeadsetFrame | undefined = context ? visiblePicker() :
      assistantFrame ?? quickFrame() ?? notebook.frame() ?? voiceOverlay ?? adjustmentFrame() ?? downloading ?? resumeFrame ?? (picker || !session ? visiblePicker() : undefined)
    if (assistantFrame) assistantFrame.surface = 'assistant'
    const hud = readingAssistant.readerStatus(context)
    if (overlay && !overlay.design) overlay.design = screenDesign(overlay)
    if (!session && overlay) {
      traceHeadset(overlay)
      return output(hud ? {...overlay,status:hud,design:overlay.design && {...overlay.design,agent:hud},assistantStatus:true} : overlay)
    }
    if (!session) return
    const {reader} = session
    const state = reader.getState()
    const frame = playing ? readingFrame(session,state,true) : overlay ?? readingFrame(session,state,false)
    traceHeadset(frame)
    if (context) return output(hud ? {...frame,design:frame.design && {...frame.design,agent:hud},assistantStatus:true} : frame)
    try {
      await output(hud && !playing && !frame.transfer ? {...frame,design:frame.design && {...frame.design,agent:hud},assistantStatus:true,status:frame.lines ? hud : (
        frame.status.split('\n').slice(0,2).filter(Boolean).join('\n') + '\n' + hud).trim()} : frame)
    } catch (error) {
      if (playing && session === active && generation === tickSequence) {
        const timing = takePlaybackTiming()
        diag.mark('display.pace-error',{wpm:state.wpm,mode:frame.wordSize ? 'bitmap' : 'system',
          transport:directPlayback ? 'bluetooth' : undefined,wordPx:frame.wordSize,reason:'word-undelivered',
          codec:timing?.codec,bytes:timing?.imageBytes,ackP95:timing?.ackMs,writeP95:timing?.writeMs,
          displayWaitP95:timing?.displayWaitMs,protectedDataAvailable:timing?.protectedDataAvailable})
        void diag.flush()
      }
      throw error
    }
    if (session !== active || generation !== tickSequence) return
    if (!(picker && pickerMode === 'library')) mirrorReading(session, playing)
  }

  function adjustmentFrame(): HeadsetFrame | undefined {
    if (!adjustment) return
    const speed = active?.reader.getState().wpm ?? defaultGlassesWpm
    if(adjustment.kind==='reading-brightness') return {word:'Reading',wordSize:playbackWordSize(speed),ink:readingInk,titles:'Reading brightness',status:INK_LABELS[readingInk-1]+'\nScroll to adjust · Tap done'}
    if (adjustment.kind === 'text-size') {
      const range = glassesWordSize!=='system' && speed > STYLED_WPM_LIMIT ? ` at up to ${STYLED_WPM_LIMIT} WPM` : ''
      return {word: 'Reading', wordSize: glassesWordSize==='system'?undefined:glassesWordSize, ink:readingInk, titles: 'Text size',
        status: `${sizeLabel()}${range}\nScroll to adjust · Tap done`}
    }
    const font = speed > STYLED_WPM_LIMIT ? 'Built-in font during playback' : `Fast mode above ${STYLED_WPM_LIMIT} WPM`
    return {word: `${speed} WPM`, titles: adjustment.enteringFast ? 'Entering fast mode' : 'Reading speed',
      status: `${font}\nScroll to adjust · Tap done`}
  }

  function mirrorReading({book, reader, words}: Active, playing: boolean) {
    if (!gateway || book.source !== gateway.url || !book.kavitaId || !book.edition) return
    const {index, wpm} = reader.getState()
    queuedFrame = {id: book.kavitaId, edition: book.edition, ...wordPosition(words, index), wpm, active: true, playing,
      sentWpm: !playing && measuredPace?.target === wpm ? measuredPace.sent : undefined,
      displayBuild: APP_VERSION, displayError}
    void sendMirror()
  }

  function playbackWordSize(wpm:number) {
    return glassesPlaybackSize(wpm,glassesWordSize)
  }

  function readingFrame({book, chapters}: Active, state: ReturnType<Reader['getState']>, playing: boolean): HeadsetFrame {
    const word = state.frame.current ?? 'Wordperch'
    const wordSize = playbackWordSize(state.wpm)
    if (playing) return {word, wordSize, ink:readingInk, status:'', playing:true, nextWord:state.frame.next}
    const chapter = chapterAt(chapters, state.index)
    const bookLeft = state.complete ? 0 : state.totalWords - state.index
    const chapterLeft = state.complete || !chapter ? 0 : chapter.startIndex + chapter.wordCount - state.index
    const actual = measuredPace?.target === state.wpm ? measuredPace.sent : undefined
    const estimateWpm = actual ? Math.min(actual, state.wpm) : state.wpm
    const remaining = [chapter ? `Ch ${Math.round(100 * (1 - chapterLeft / Math.max(1, chapter.wordCount)))}% ${duration(chapterLeft, estimateWpm)}` : '',
      `Book ${Math.round(state.progress * 100)}% ${duration(bookLeft, estimateWpm)}`].filter(Boolean).join(' · ')
    const mode = state.complete ? 'Finished' : 'Paused'
    const pace = actual ? `${actual} WPM sent · ${state.wpm} target` : `${state.wpm} WPM target`
    const wake = voicePreference.wake && !state.complete ? wakeStatus : ''
    const status = [`${mode} · ${pace}`,remaining,wake].filter(Boolean).join('\n')
    const titles = [book.title, chapter?.title].filter(Boolean).join('\n')
    return {word, status, titles, wordSize,ink:readingInk,design:{kind:'reader',ink:readingInk,scope:book.title,title:chapter?.title,word,size:wordSize,
      meter:chapter ? 'Chapter '+Math.round(100*(1-chapterLeft/Math.max(1,chapter.wordCount)))+'% · '+duration(chapterLeft,estimateWpm) : '',
      bookMeter:'Book '+Math.round(state.progress*100)+'% · '+duration(bookLeft,estimateWpm),foot:state.wpm+' WPM',agent:displayError ? 'Display paused · Tap to retry' : wake}}
  }

  async function sendMirror() {
    if (!gateway || mirrorInFlight) return
    mirrorInFlight = true
    try {
      while (queuedFrame) {
        const frame = queuedFrame
        queuedFrame = undefined
        await gateway.sendMirror(frame).catch(() => {})
      }
    } finally { mirrorInFlight = false }
  }

  function stopClock() {
    tickSequence += 1
    cancelCadence?.()
    cancelCadence = undefined
  }

  function stop() {
    stopClock()
    playlist = false
    active?.reader.actions.pause()
  }

  function pauseOnError() {
    const wasPlaying = playlist
    stop()
    draw()
    if (wasPlaying && output) void publish().catch(() => {})
    if (usedHeadset && active) mirrorReading(active, false)
    el('reader-status').textContent = output ? 'Glasses paused. Tap to retry.' : 'Glasses disconnected.'
    saveInBackground()
  }

  function schedule() {
    stopClock()
    const session = active
    if (!playlist || !session || following) return
    if (!visitAt) selectVisit(session.book,true)
    const generation = tickSequence
    const {baseDwellMs: dwell, wpm} = session.reader.getState()
    const recentSends = [performance.now()]
    const transport = directPlayback ? 'bluetooth' : undefined
    const size = playbackWordSize(wpm)
    let lastPaceTrace = performance.now()
    const intervals:({gap:number}&Partial<PlaybackTiming>)[] = []
    measuredPace = undefined
    cancelCadence = startCadence(dwell, async () => {
      if (generation !== tickSequence || session !== active) return false
      const previous = session.reader.getState().index
      const chapter = chapterAt(session.chapters, previous)
      if (chapter && !chapter.frontMatter && previous < chapter.startIndex+chapter.wordCount) confirmReadWord(session,previous,chapter)
      if (stopAtChapter.checked && chapter && !chapter.frontMatter && previous + 1 === chapter.startIndex + chapter.wordCount) {
        write('wordperch.chapter-stop',{edition:session.book.edition || session.book.id,index:previous})
        notebook.boundary(previous + 1 < session.words.tokens.length)
        return false
      }
      const state = session.reader.tick()
      if (state.complete) playlist = false
      try {
        takePlaybackTiming()
        await publish()
      } catch {
        if (session === active && generation === tickSequence) {
          session.reader.actions.jumpTo(previous)
          pauseOnError()
        }
        return false
      }
      if (session !== active || generation !== tickSequence) return false
      if (state.complete) stop()
      else if (output) {
        const now = performance.now()
        intervals.push({gap:now-recentSends.at(-1)!,...takePlaybackTiming()})
        if (intervals.length>24) intervals.shift()
        recentSends.push(now)
        if (recentSends.length > 25) recentSends.shift()
        if (recentSends.length >= 9) {
          const interval = (recentSends.at(-1)! - recentSends[0]) / (recentSends.length - 1)
          measuredPace = {target: wpm, sent: Math.round(60000 / interval)}
          if (performance.now() - lastPaceTrace >= 4000) {
            lastPaceTrace=performance.now()
            const p95 = (key:keyof typeof intervals[number]) => {
              const values=intervals.map(sample=>sample[key]).filter((value):value is number=>typeof value==='number').sort((a,b)=>a-b)
              return values.length ? Math.round(values[Math.ceil(values.length*.95)-1]) : undefined
            }
            const last = intervals.at(-1)
            diag.mark('display.pace',{wpm,count:recentSends.length-1,sentWpm:measuredPace.sent,
              mode:size && last?.codec!=='system-recovery' ? 'bitmap' : 'system',
              transport,gapP95:p95('gap'),bridgeP95:p95('roundTrip'),nativeP95:p95('nativeMs'),
              displayWaitP95:p95('displayWaitMs'),gattP95:p95('gattWaitMs'),composeP95:p95('composeMs'),
              encodeP95:p95('encodeMs'),writeP95:p95('writeMs'),ackP95:p95('ackMs'),
              wordPx:size,bytes:p95('imageBytes'),codec:last?.codec,protectedDataAvailable:last?.protectedDataAvailable})
            void diag.flush()
          }
        }
      }
      if (!output || !document.hidden) draw()
      if (shouldSaveProgress({force: false, complete: state.complete, index: state.index, lastSavedIndex: lastSaveIndex})) saveInBackground()
      return !state.complete
    },directPlayback && hostPort ? waitForNativePlayback : undefined,Boolean(directPlayback && hostPort && size))
  }

  function saveInBackground() {
    if (!active || following) return
    const {book, reader, words, chapters} = active
    const state = reader.getState()
    const savedAt = Date.now()
    const position = wordPosition(words, state.index)
    const checkpoint = {...progressFromReader(reader), ...position, savedAt}
    const updated = {...book, progress: checkpoint, updatedAt: savedAt}
    active.book = updated
    books = books.map(entry => entry.id === book.id ? updated : entry)
    if (usedHeadset) {
      try { write(HEADSET_CHECKPOINT, {id: book.id, edition: book.edition, progress: checkpoint}) } catch { /* IndexedDB still has the checkpoint. */ }
    }
    updateDashboard()
    lastSaveIndex = state.index
    const spine = chapterAt(spineStarts(book), position.index)?.spineIndex
    pendingBookmarks.set(book.id, checkpoint)
    void persistBookmarks()
    if (book.kavitaId && book.source && book.edition && spine) {
      try {
        const queue = read<Record<string, Locator>>(OUTBOX, {})
        queue[book.id] = {id: book.kavitaId, edition: book.edition, ...position, wpm: state.wpm,
          fraction: state.progress, spine, savedAt, complete: state.complete,
          title: book.title, chapter: chapterAt(chapters, state.index)?.title}
        write(OUTBOX, queue)
        void flush().catch(() => {})
      } catch { /* A full local cache should not interrupt playback. */ }
    }
  }

  async function persistBookmarks() {
    if (persistingBookmarks) return
    persistingBookmarks = true
    try {
      while (pendingBookmarks.size) {
        const [id, checkpoint] = pendingBookmarks.entries().next().value!
        await library.updateProgress(id, checkpoint)
        if (pendingBookmarks.get(id) === checkpoint) pendingBookmarks.delete(id)
      }
    } catch { /* Retry the latest checkpoint the next time the app saves or wakes. */ }
    finally { persistingBookmarks = false }
  }

  async function flush() {
    const server = gateway
    if (!server || writing) return
    const source = `kavita:${server.url}:`
    writing = true
    try {
      for (const [key, locator] of Object.entries(read<Record<string, Locator>>(OUTBOX, {}))) {
        if (gateway !== server) break
        if (!key.startsWith(source)) continue
        let synced = false
        try {
          const result = await server.checkpoint(locator)
          synced = Boolean(result.kavitaSynced)
        } catch (error) {
          synced = error instanceof GatewayError && error.status === 409
        }
        const current = read<Record<string, Locator>>(OUTBOX, {})
        if (synced && current[key]?.savedAt === locator.savedAt) {
          delete current[key]
          write(OUTBOX, current)
        }
      }
    } finally {
      writing = false
      if (gateway === server) {
        if (Object.keys(read<Record<string, Locator>>(OUTBOX, {})).some(key => key.startsWith(source))) retrySync()
        else if (!catalogIssue && !resuming && resumeStatus !== 'unavailable') retryMs = 4000
      } else void flush().catch(() => {})
    }
  }

  function showChapters() {
    if (!active) return
    const list = el('chapter-list')
    list.replaceChildren()
    const current = chapterAt(active.chapters, active.reader.getState().index)
    for (const chapter of active.contents) {
      const button = node('button', 'chapter-button', chapter.title)
      button.style.setProperty('--depth', String(Math.min(3, chapter.level)))
      if (chapter.startIndex === current?.startIndex && chapter.title === current.title) button.setAttribute('aria-current', 'location')
      button.onclick = () => { chapters.close(); void seek(chapter.startIndex) }
      list.append(button)
    }
    chapters.showModal()
    list.querySelector('[aria-current="location"]')?.scrollIntoView({block: 'nearest'})
  }

  async function seek(index: number) {
    if (!active || following) return
    if (!visitAt) selectVisit(active.book,true)
    localStorage.removeItem('wordperch.chapter-stop')
    readerEdits += 1
    stop()
    active.reader.actions.jumpTo(index)
    active.reader.actions.pause()
    draw(true)
    await publish().catch(pauseOnError)
    saveInBackground()
  }

  async function back(scope: ShelfScope = 'all', glasses = false) {
    editionPreview=undefined
    if (notebook.active()) notebook.close()
    cancelDownload()
    resumeStatus = undefined
    openGeneration += 1
    stop()
    saveInBackground()
    if (output && gateway && active?.book.kavitaId && active.book.edition) {
      queuedFrame = {id: active.book.kavitaId, edition: active.book.edition,
        ...wordPosition(active.words, active.reader.getState().index), wpm: active.reader.getState().wpm, active: false, playing: false}
      void sendMirror()
    }
    if (!glasses) active = null
    following = false
    for (const sheet of [appearance, playback, chapters]) if (sheet.open) sheet.close()
    picker = true
    pickerMode = 'library'
    libraryView = {kind:'home'}
    libraryTrail = []
    pickerIndex = 0
    if (scope !== 'all') enterLibraryView({kind:scope})
    shelfScope = scope
    view.hidden = true
    shelf.hidden = false
    playlist = false
    if (!glasses) write(ACTIVE_BOOK, '')
    drawShelf()
    void loadBooks().catch(() => {})
    refreshIfStale()
    await publish().catch(() => {})
  }

  function changeWordSize(direction: number) {
    glassesWordSize = stepReadingSize(glassesWordSize,direction)
    write(GLASSES_WORD_SIZE_PREF, glassesWordSize)
  }

  async function action(command: Action, glasses = false) {
    if(glasses && command==='quick-menu'){
      stop();quickPage='root';quickIndex=0;await publish();return
    }
    if(glasses && quickPage){
      if(command==='rewind'||command==='advance'){quickIndex=Math.min(quickRows().length-1,Math.max(0,quickIndex+(command==='advance'?1:-1)));await publish();return}
      if(command==='toggle'){await quickSelect(quickIndex);return}
      if(command==='exit'){await quickBack();return}
      quickPage=undefined
    }
    if (command === 'notebook' || command === 'quiz') {
      adjustment=undefined;voiceOverlay=undefined
      await notebook.open(command==='quiz'?'quiz':'list',!glasses,glasses && command==='notebook')
      return
    }
    if (glasses && notebook.active() && await notebook.input(command)) return
    if (glasses && command === 'toggle' && resumeStatus && !downloading && !adjustment && !voiceOverlay) {
      if (resumeStatus === 'empty') { await back('all', true); return }
      startupInteraction = false
      void restoreRecentBook()
      return
    }
    if (glasses && failedDownload && command === 'toggle') {
      void download(failedDownload,undefined,true)
      return
    }
    if (glasses && downloading && ['rewind','advance'].includes(command)) return
    if (glasses && downloading && command === 'toggle') {
      cancelDownload()
      if (resumeStatus === 'looking') resumeStatus = 'unavailable'
      await publish()
      return
    }
    if (voiceOverlay && command !== 'exit') {
      voiceOverlay = undefined
      if (command === 'toggle') { await publish(); return }
    }
    if (glasses && (command === 'reading-speed' || command === 'text-size' || command === 'reading-brightness')) {
      adjustment = {kind: command, resume: adjustment?.resume ?? playlist}
      readerEdits += 1
      stop()
      draw()
      await publish().catch(pauseOnError)
      return
    }
    if (adjustment) {
      if (glasses && (command === 'rewind' || command === 'advance')) {
        const direction = command === 'rewind' ? 1 : -1
        if(adjustment.kind==='reading-brightness'){
          readingInk=Math.max(1,Math.min(4,readingInk+direction))
          write('wordperch.reading-ink',readingInk)
        }else if (adjustment.kind === 'text-size') {
          changeWordSize(direction)
          measuredPace = undefined
        } else {
          const previous = active?.reader.getState().wpm ?? defaultGlassesWpm
          const speed = clampWpm(previous + direction * WPM_STEP)
          adjustment.enteringFast = previous <= STYLED_WPM_LIMIT && speed > STYLED_WPM_LIMIT
          if (active) {
            active.reader.actions.setWpm(speed)
            draw()
            saveInBackground()
          } else {
            defaultGlassesWpm = speed
            write(GLASSES_WPM_PREF, speed)
          }
        }
        await publish().catch(pauseOnError)
        return
      }
      const resume = adjustment.resume
      adjustment = undefined
      if (glasses && command === 'toggle') {
        if (resume && active && !picker && !following) {
          active.reader.actions.resume()
          playlist = true
        }
        draw()
        await publish().catch(pauseOnError)
        schedule()
        saveInBackground()
        return
      }
    }
    if(glasses && editionPreview && !downloading && ['rewind','advance','toggle'].includes(command)){
      if(command==='toggle'){
        const {item}=editionPreview
        if(item.book)await openBook(item.book)
        else void download(item.entry,undefined,true)
      }
      return
    }
    if (glasses && picker && ['rewind', 'advance', 'toggle'].includes(command)) {
      const direction = command === 'rewind' ? -1 : 1
      if (command !== 'toggle') {
        if (pickerMode === 'words' && active) {
          pickerIndex = Math.max(0, Math.min(active.words.tokens.length - 1, pickerIndex + direction))
        } else pickerIndex += direction
      } else if (pickerMode === 'words' && active) {
        picker = false
        await seek(pickerIndex)
        return
      }
      else if (pickerMode === 'chapters' && active) {
        const chapter = active.contents[pickerIndex]
        if (chapter) {
          picker = false
          await seek(chapter.startIndex)
          return
        }
      } else {
        const row = glassesShelf().rows[pickerIndex]
        if (row?.back) libraryParent()
        else if (row?.view) enterLibraryView(row.view)
        else if (row?.book) {
          if (await readingAssistant.confirmBook(row.book.entry.id)) return
          if (readingAssistant.choosingBook()) readingAssistant.close(false)
          const preview:NonNullable<typeof editionPreview>={item:row.book,art:loadJacket(row.book.entry,row.book.book).catch(()=>undefined)}
          editionPreview=preview
          void preview.art.then(jacket=>{
            if (editionPreview!==preview || !jacket) return
            preview.jacket=jacket
            if (!downloadJob) void publish().catch(()=>{})
          })
        } else {
          libraryParent()
        }
      }
      await publish()
      return
    }
    if (command === 'library' || command === 'recent' || command === 'downloaded') {
      await back(command === 'library' ? 'all' : command, glasses)
      return
    }
    if (command === 'exit') {
      cancelDownload()
      resumeStatus = undefined
      stop()
      saveInBackground()
      if (output && active?.book.kavitaId && active.book.edition) {
        queuedFrame = {id: active.book.kavitaId, edition: active.book.edition, ...wordPosition(active.words, active.reader.getState().index),
          wpm: active.reader.getState().wpm, active: false, playing: false}
        void sendMirror()
      }
      return
    }
    if (!active || following) return
    if (usedHeadset && !output && command === 'toggle') {
      pauseOnError()
      return
    }
    readerEdits += 1
    if (command === 'chapters') {
      stop()
      if (glasses) {
        const current = chapterAt(active.chapters, active.reader.getState().index)
        picker = true
        pickerMode = 'chapters'
        pickerIndex = Math.max(0, active.contents.findIndex(chapter => chapter.startIndex === current?.startIndex && chapter.title === current.title))
      }
      else showChapters()
    } else if (command === 'resume-book') {
      cancelDownload()
      shelf.hidden = true
      view.hidden = false
      picker = false
    } else if (glasses && (command === 'browse' || command === 'rewind' || command === 'advance')) {
      const {index} = active.reader.getState()
      if (command === 'browse' || !playlist) {
        stop()
        picker = true
        pickerMode = 'words'
        pickerIndex = index
      } else {
        active.reader.actions.adjustWpm(command === 'rewind' ? WPM_STEP : -WPM_STEP)
      }
    } else if (command === 'toggle') {
      if (playlist) stop()
      else {
        if (active.reader.getState().complete) active.reader.actions.restart()
        active.reader.actions.resume()
        playlist = true
      }
      if (!glasses) readerTools = !playlist
    } else if (command === 'rewind') active.reader.actions.rewindSentence()
    else if (command === 'advance') active.reader.actions.nextSentence()
    else if (command === 'slower') active.reader.actions.adjustWpm(-WPM_STEP)
    else if (command === 'faster') active.reader.actions.adjustWpm(WPM_STEP)
    else stop()
    await publishReaderChange()
  }

  async function publishReaderChange() {
    if(active && !following && !visitAt)selectVisit(active.book,true)
    stopClock()
    draw()
    await publish().catch(pauseOnError)
    schedule()
    saveInBackground()
  }

  function stepPage(direction: number) {
    if (!active || following || playlist) return
    const {index} = active.reader.getState()
    const pageIndex = pageAt(active.pages, index)
    const page = active.pages[pageIndex + direction]
    if (direction === 1 && page) {
      for (let token = active.pages[pageIndex].start; token < page.start; token++) {
        const chapter = chapterAt(active.chapters,token)
        if (chapter && !chapter.frontMatter && token < chapter.startIndex + chapter.wordCount)
          confirmReadWord(active,token,chapter)
      }
    }
    if (page) void seek(page.start)
  }

  function startMirror() {
    mirrorAbort?.abort()
    if (!native || !gateway) return
    const server = gateway
    const abort = new AbortController()
    mirrorAbort = abort
    let after = '0'
    const run = async () => {
      while (!abort.signal.aborted) {
        try {
          const frame = await server.mirror(after, abort.signal)
          if (abort.signal.aborted) return
          if (!frame) {
            if (following && playlist && Date.now() - mirrorIdleSince > 12000) { stop(); draw() }
            continue
          }
          mirrorIdleSince = Date.now()
          after = frame.time
          if (!frame.active) {
            ignoredMirrorBook = ''
            if (following) { stop(); following = false; draw(); saveInBackground() }
            continue
          }
          if (ignoredMirrorBook === frame.id || (!following && shelf.hidden && active?.book.kavitaId !== frame.id)) continue
          let local = getBook(frame.id)
          if (!local) {
            const entry = catalog.find(book => book.id === frame.id)
            if (!entry) continue
            const input = await server.book(entry)
            if (input.edition !== frame.edition || abort.signal.aborted) continue
            local = await library.add(input)
            books = await library.list()
          }
          if (local.edition !== frame.edition) continue
          if (!following || active?.book.id !== local.id) await openBook(local, frame)
          else {
            active.reader.actions.jumpTo(readingIndex(active.words, frame))
            active.reader.actions.setWpm(frame.wpm)
            active.reader.actions.pause()
            playlist = frame.playing
            draw()
          }
        } catch {
          if (following) { stop(); following = false; draw() }
          if (!abort.signal.aborted) await new Promise(resolve => setTimeout(resolve, 1800))
        }
      }
    }
    void run()
  }

  for (const [id, name] of Object.entries({play: 'toggle', pause: 'pause', rewind: 'rewind', advance: 'advance', slower: 'slower', faster: 'faster', back: 'library', toc: 'chapters'})) {
    el(id).addEventListener('click', () => void action(name as Action))
  }
  el('end-mirror').addEventListener('click', () => {
    ignoredMirrorBook = active?.book.kavitaId ?? ''
    stop()
    following = false
    draw()
    // A passive mirror leaves the glasses' saved location under their control.
  })
  el('take-note').onclick=() => {void notebook.open('compose',true)}
  el('library-notebook').onclick=() => {void notebook.open('list',true,true)}
  el('open-notebook').onclick=() => {void notebook.open('list',true)}
  el('assistant-ai-settings').onclick = () => {
    setup.close()
    notebook.openAISettings()
  }
  el('reader-assistant').addEventListener('click', () => { openReadingAssistant(false) })
  el('assistant-history').onclick = () => {
    if (openReadingAssistant(false)) void readingAssistant.turn('Show conversation history')
  }
  window.setInterval(() => {
    if (Date.now() >= nextDiagnosticHeartbeat) {
      nextDiagnosticHeartbeat = Date.now() + 30_000
      diag.mark('app.heartbeat')
    }
    void dashboard.flush(); void notebook.sync(); void syncAgentName(); void assistantMemory.sync(); void diag.flush()
  },10000)
  window.addEventListener('online',() => {
    diag.mark('app.network'); void dashboard.flush(); void notebook.sync(); void syncAgentName(); void assistantMemory.sync(); void reconcilePendingBooks()
  })
  window.addEventListener('offline',() => diag.mark('app.network'))
  document.addEventListener('visibilitychange', () => {
    diag.mark('app.visibility')
    void diag.flush()
    if (!document.hidden) {void reconcilePendingBooks(); void assistantMemory.sync()}
  })
  window.addEventListener('pagehide',() => {readingAssistant.close(false); diag.mark('app.page-hide'); void diag.flush()})
  el('previous-page').addEventListener('click', () => stepPage(-1))
  el('next-page').addEventListener('click', () => stepPage(1))
  el('reader-toggle').addEventListener('click', () => showReaderTools(!readerTools))
  el('type-size').addEventListener('click', () => appearance.showModal())
  el('playback-settings').addEventListener('click', () => playback.showModal())
  el('close-reader-appearance').addEventListener('click', () => appearance.close())
  el('close-reader-playback').addEventListener('click', () => playback.close())
  el('close-chapters').addEventListener('click', () => chapters.close())
  function resizeText(direction: number) {
    fontScale = Math.max(-2, Math.min(4, fontScale + direction))
    write('flowread.font-scale', fontScale)
    updateFont()
    fitPages()
  }
  el('font-smaller').addEventListener('click', () => resizeText(-1))
  el('font-larger').addEventListener('click', () => resizeText(1))
  let touchStart: {x: number; y: number} | undefined
  let suppressTapUntil = 0
  article.addEventListener('touchstart', event => {
    const touch = event.changedTouches[0]
    touchStart = touch ? {x: touch.clientX, y: touch.clientY} : undefined
  }, {passive: true})
  article.addEventListener('touchend', event => {
    const touch = event.changedTouches[0]
    const start = touchStart
    touchStart = undefined
    if (!start || !touch || playlist || following) return
    const dx = touch.clientX - start.x
    const dy = touch.clientY - start.y
    if (Math.abs(dx) > 55 && Math.abs(dx) > Math.abs(dy) * 1.5) {
      suppressTapUntil = Date.now() + 180
      stepPage(dx < 0 ? 1 : -1)
    }
  }, {passive: true})
  article.addEventListener('touchcancel', () => { touchStart = undefined }, {passive: true})
  article.onclick = event => {
    if (Date.now() < suppressTapUntil || document.getSelection()?.isCollapsed === false) return
    const word = (event.target as HTMLElement).closest<HTMLElement>('[data-index]')
    if (readerTools && word && !following) { void seek(Number(word.dataset.index)); return }
    const bounds = article.getBoundingClientRect()
    const x = (event.clientX - bounds.left) / bounds.width
    if (!playlist && !following && (x < .15 || x > .85)) stepPage(x < .15 ? -1 : 1)
    else showReaderTools(!readerTools)
  }
  article.onkeydown = event => {
    if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') {
      event.preventDefault()
      stepPage(event.key === 'ArrowLeft' ? -1 : 1)
    } else if (event.key === 'Enter' || (event.key === 'Escape' && readerTools)) {
      event.preventDefault()
      showReaderTools(!readerTools)
    }
  }
  wpm.onchange = async () => {
    if (!active || following) return
    readerEdits += 1
    const state = active.reader.actions.setWpm(Number(wpm.value))
    wpm.value = String(state.wpm)
    await publishReaderChange()
  }
  const gatewayInput = document.querySelector<HTMLInputElement>('#server')
  const onboarding = el<HTMLDialogElement>('library-onboarding')
  function openSettings() {
    if (gatewayInput) gatewayInput.value = profile?.url ?? ''
    el<HTMLInputElement>('gateway-access-key').value = profile?.accessKey ?? ''
    el('setup-status').textContent = ''
    el('connection-form').hidden = librarySource === 'files'
    setup.showModal()
  }
  function selectLibrarySource(source?: LibrarySource) {
    if (!source && (librarySource || !shouldOnboard)) return
    librarySource = source ?? 'files'
    try { write(LIBRARY_SOURCE, librarySource) } catch { /* Apply the selection for this session. */ }
    cancelDownload()
    if (librarySource === 'files') {
      mirrorAbort?.abort()
      gateway = null
      queuedFrame = undefined
      replaceCatalog([])
      el('shelf-status').textContent = ''
      drawShelf()
      return
    }
    if (!gateway && profile) gateway = new Gateway(profile)
    openSettings()
    void reload().catch(() => {})
  }
  el('connection').addEventListener('click', openSettings)
  el('change-library-source').addEventListener('click', () => {
    setup.close()
    onboarding.showModal()
  })
  gatewayInput?.addEventListener('input', () => {
    el<HTMLInputElement>('gateway-access-key').value = ''
  })
  el('close-setup').addEventListener('click', () => setup.close())
  el<HTMLFormElement>('connection-form').onsubmit = async event => {
    event.preventDefault()
    el('setup-status').textContent = 'Connecting…'
    try {
      const accessKey = el<HTMLInputElement>('gateway-access-key').value.trim() || undefined
      const url = sharedGateway ?? gatewayInput?.value.trim() ?? ''
      const server = new Gateway({url, accessKey})
      const list = await server.library()
      cancelDownload()
      gateway = server
      profile = {url: server.url, accessKey}
      shareVoiceProfile()
      write(PROFILE, profile)
      void syncAgentName()
      void assistantMemory.sync()
      rememberCatalog(server.url, list)
      replaceCatalog(list)
      lastCatalogSync = Date.now()
      catalogIssue = false
      void cached.write(catalogKey(server.url), list).catch(() => {})
      setup.close()
      startMirror()
      await reload()
    } catch (error) {
      el('setup-status').textContent = error instanceof GatewayError ? error.message : connectionMessage
    }
  }
  el('refresh').addEventListener('click', () => void reload())
  el('import').addEventListener('click', () => fileInput.click())
  fileInput.onchange = async () => {
    const file = fileInput.files?.[0]
    if (!file) return
    try {
      const book = await importEpubToLibrary(library, await file.arrayBuffer(), file.name)
      books = await library.list()
      await openBook(book)
    } catch (error) { el('shelf-status').textContent = error instanceof Error ? error.message : 'This EPUB could not be read.' }
    fileInput.value = ''
  }
  el('shelf-scopes').onclick = event => {
    const button = (event.target as HTMLElement).closest<HTMLButtonElement>('button[data-scope]')
    if (!button) return
    shelfScope = button.dataset.scope as ShelfScope
    drawShelf()
  }
  el<HTMLSelectElement>('shelf-sort').onchange = event => {
    shelfSort = (event.target as HTMLSelectElement).value as ShelfSort
    write('flowread.shelf-sort', shelfSort)
    drawShelf()
  }
  el('shelf-layout').addEventListener('click', () => {
    shelfLayout = shelfLayout === 'grid' ? 'list' : 'grid'
    write('flowread.shelf-layout', shelfLayout)
    drawShelf()
  })
  window.addEventListener('online', () => { void reload(); startMirror() })
  document.addEventListener('visibilitychange', () => {
    if (document.hidden) {
      if (!output && !following && playlist) void action('pause')
      else if (!following) saveInBackground()
    } else { draw(true); void persistBookmarks(); refreshIfStale() }
  })
  window.addEventListener('pagehide', () => { if (usedHeadset) saveInBackground() })
  drawShelf()
  if (shouldOnboard) onboarding.showModal()
  const shelfReady = loadBooks().catch(() => {})
  void loadCatalogCache().catch(() => {})
  void shelfReady.then(startMirror)
  void refreshCatalog()
  void syncAgentName()
  diag.mark('app.started')
  return {
    async output(callback: Output) {
      if (!canUseHeadset) return
      output = callback
      const firstLaunch = !usedHeadset
      usedHeadset = true
      el('reader-status').textContent = ''
      if(downloadJob || failedDownload){await publish();return}
      const interrupted=read<{source:string;entry:CatalogEntry;since:number}|null>('wordperch.open-transfer',null)
      if(firstLaunch && interrupted?.source===gateway?.url && interrupted?.entry?.id && Date.now()-interrupted.since<86400000){
        failedDownload=interrupted.entry
        downloading={word:'Resume download',lines:[interrupted.entry.title],status:'Tap to continue',
          design:{kind:'transfer',scope:'Interrupted download',title:interrupted.entry.title,phase:'Ready to resume',foot:'Tap to continue'}}
        diag.mark('gateway.download-recovered')
        await publish()
        return
      }
      const id = read(ACTIVE_BOOK, '')
      if (firstLaunch) launchCopy ??= readLaunchBook()
      const hot = launchCopy && (!id || launchCopy.id === id) ? launchCopy : undefined
      const recent = books.find(book => matchesBookId(book, id)) ?? hot ??
        (firstLaunch ? viewShelf(allBooks(), 'recent', 'recent')[0]?.book : undefined)
      if (!active && recent) {
        const opened = openBook(recent,undefined,false)
        if (firstLaunch) void restoreRecentBook(recent)
        await opened
      }
      else {
        if (firstLaunch && !active) {
          void restoreRecentBook()
          // On older installs, get the requested book directly while the shelf loads.
          const saved = id ? library.get(id).catch(() => undefined) : Promise.resolve(undefined)
          const restore = (book?: Book) => {
            if (!active && output && !startupInteraction && book) void openBook(book,undefined,false).catch(() => {})
          }
          void saved.then(restore)
          void shelfReady.then(() => {
            restore(books.find(book => matchesBookId(book, id)) ?? viewShelf(allBooks(), 'recent', 'recent')[0]?.book)
          })
        } else await publish()
      }
      if (!firstLaunch) refreshIfStale()
    },
    scrollBatch(direction:'advance'|'rewind',count:number) {
      return scrollHeadset((direction==='advance'?1:-1)*count)
    },
    async action(command: Action) { startupInteraction = true; await action(command, true) },
    setDirectPlayback(direct:boolean) {directPlayback=direct},
    playbackTiming(timing:PlaybackTiming) {playbackSample.timing=timing},
    readingAssistant,
    openReadingAssistant,
    async directVoiceTurn(text: string) {
      if (!directVoice || !readingAssistant.active()) {
        if (!openReadingAssistant(true,false,false,true)) return false
      }
      await readingAssistant.turn(text)
      return true
    },
    voicePreference: () => ({...voicePreference,name:agentName}),
    onVoicePreferenceChange(handler: () => void) { voicePreferenceChanged = handler },
    setHeadsetInput(handler: (event: ReaderEventAction) => Promise<boolean>) {headsetInput = handler},
    canWakeAssistant: () => Boolean(output && !following && !setup.open && !voiceOverlay && !readingAssistant.active()),
    showWakeStatus(message: string) {
      if (wakeStatus === message) return
      wakeStatus = message
      el('wake-status').textContent = message
      if (output && !playlist && !readingAssistant.active()) void publish().catch(pauseOnError)
    },
    async backInLibrary() {
      if(await quickBack())return true
      if(notebook.active())return notebook.backForHeadset()
      if (downloading || adjustment || voiceOverlay || notebook.active() || !libraryParent()) return false
      await publish()
      return true
    },
    async prepareDictation() {
      if (!active) {
        const last = launchCopy ?? readLaunchBook() ?? (await library.list())[0]
        if (last) await openBook(last)
      }
      await notebook.prepare()
    }, appendDictation: notebook.append, finishDictation: notebook.finish,
    dictationListening: notebook.listening, dictationIssue: notebook.issue,
    async startVoiceSearch() {
      if(notebook.active())notebook.close()
      startupInteraction = true
      cancelDownload()
      resumeStatus = undefined
      if (!gateway) throw new Error('Connect your library on your phone first.')
      adjustment = undefined
      stop()
      draw()
      saveInBackground()
      voiceOverlay = {word: 'Listening', lines: ['Say a book title or author'], status: 'Tap to search'}
      await publish()
    },
    async finishVoiceSearch(audio: ArrayBuffer, signal: AbortSignal) {
      if (!gateway) throw new Error('Connect your library on your phone first.')
      voiceOverlay = {word: 'Searching', lines: ['Looking for your book'], status: ''}
      await publish()
      const transcript = await gateway.voiceQuery(audio, signal)
      if (signal.aborted) return
      voiceOverlay = undefined
      picker = true
      pickerMode = 'library'
      libraryView = {kind:'home'}
      libraryTrail = []
      pickerIndex = 0
      enterLibraryView({kind:'search',query:transcript})
      await publish()
    },
    async voiceError(message: string) {
      voiceOverlay = {word: 'Voice search unavailable', lines: [message], status: 'Tap to return'}
      await publish()
    },
    cancelVoiceSearch() { voiceOverlay = undefined },
    reportDisplayError(reason?: string) { displayError = reason },
    trace: diag.mark,
    assistantReadyTone() {
      if (!voicePreference.speak || lastReadyTone === assistantInvocation) return
      lastReadyTone = assistantInvocation
      gptSpeech.readyTone()
    },
    reconnectNetwork() { refreshIfStale(); void notebook.sync(); void syncAgentName(); void assistantMemory.sync(); void diag.flush() },
    disconnect() { if (!output) return; if(downloadJob)diag.mark('gateway.download-disconnected'); output = null; displayedHeadset = undefined; displaySignature = ''; readingAssistant.close(false); voiceOverlay = undefined; adjustment = undefined; pauseOnError() },
  }
}

export type FlowReadApp = ReturnType<typeof mount>
