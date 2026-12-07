import type {ReaderIntent, ReaderToolState, ReaderToolsExchange, ReaderToolResult} from './reader-tools'
import type {WidgetReading} from './widget-reading'
import { prepareBook } from './prepare-book'
import { transferBook } from './book-transfer'
import { cached } from './storage'
import type { Book } from './library'
import type { LocalNote, VaultNote, Quiz, AssistantOptions, QuizSettings } from './notebook'
import type { WordPosition } from './words'
import type { ReadingTask, ReadingReply, ReaderVoiceAction } from './reading-assistant'
import type { ConversationPage, ConversationTurn } from './assistant-memory'
import type { DiagnosticEvent } from './diagnostics'

export type Connection = {url: string; accessKey?: string}
export type CatalogEntry = {id: string; title: string; author: string; authors?: string[]; genres?: string[]; cover: boolean; coverRevision?: string}
export type Locator = WordPosition & {
  id: string; edition: string; spine: number; fraction: number;
  wpm: number; savedAt: number; complete?: boolean; kavitaSynced?: boolean;
  title?: string; chapter?: string;
}
export type Mirror = WordPosition & {
  id: string; edition: string; wpm: number; active: boolean; playing: boolean; time: string; sentWpm?: number
  displayBuild?: string; displayError?: string
}
export type GatewayProgress = {exact: Locator | null; kavita: {spine: number; timestamp: number | string; device?: string} | null}

export class GatewayError extends Error {
  constructor(message: string, readonly status: number, readonly conflict?: Locator, readonly note?: VaultNote) {
    super(message)
  }
}

export class Gateway {
  readonly url: string
  private readonly accessKey?: string
  constructor(connection: Connection) {
    const endpoint = new URL(connection.url)
    const localDevelopment = endpoint.protocol === 'http:' && ['localhost', '127.0.0.1'].includes(endpoint.hostname)
    if (endpoint.protocol !== 'https:' && !localDevelopment) {
      throw new Error('Use the private HTTPS address for your library.')
    }
    if (endpoint.username || endpoint.password || endpoint.search || endpoint.hash) throw new Error('Use the library address only.')
    this.url = endpoint.href.replace(/\/$/, '')
    this.accessKey = connection.accessKey
  }

  private async request(path: string, body?: object, timeout = 15000, signal?: AbortSignal, range?: string, keepalive = false) {
    const cancellation = AbortSignal.timeout(timeout)
    const audio = body instanceof ArrayBuffer
    const headers = new Headers()
    if (range) headers.set('Range',range)
    if (body) headers.set('Content-Type', audio ? 'application/octet-stream' : 'application/json')
    if (this.accessKey) headers.set('Authorization', 'Bearer ' + this.accessKey)
    const response = await fetch(this.url + path, {
      method: body ? 'POST' : 'GET',
      headers,
      body: audio ? body : body ? JSON.stringify(body) : undefined,
      signal: signal ? AbortSignal.any([signal, cancellation]) : cancellation,
      credentials: 'omit', redirect: 'error',
      keepalive,
    })
    if (!response.ok) {
      const {error, exact, current} = await response.json().catch(() => ({}))
      throw new GatewayError(error ?? (response.status === 401 ? 'Check your gateway access key.' : 'Could not reach the library.'), response.status, exact, current)
    }
    return response
  }

  async recordingStatus(id: string): Promise<string> {
    return (await (await this.request('/notes/recordings/' + encodeURIComponent(id))).json()).status
  }

  async uploadRecording(n: LocalNote) {
    const {id, operation, edition, title, chapter, quote, position, created, revision} = n
    const meta = new TextEncoder().encode(JSON.stringify({id, operation, edition, title, chapter, quote, position, created, revision,model:n.model}))
    const head = new Uint8Array(4)
    new DataView(head.buffer).setUint32(0,meta.length)
    const payload = new Blob([head,meta,n.audio!])
    await this.request('/notes/recordings/' + encodeURIComponent(id),await payload.arrayBuffer(),60000)
  }

  async notes(): Promise<VaultNote[]> {
    return (await this.request('/notes')).json()
  }

  async saveNote(note: LocalNote): Promise<VaultNote> {
    const {id, operation, text, revision, edition, title, chapter, quote, position, created} = note
    return (await this.request('/notes', {id, operation, text, revision, edition, title, chapter, quote, position, created,original:note.original,suggestedFrom:note.suggestedFrom,suggestion:note.suggestion,citation:note.citation,
      structured:note.structured,headline:note.headline,bookId:note.bookId})).json()
  }

  async tvLive(change: Record<string, unknown>, signal?: AbortSignal): Promise<{
    version: number; draftVersion:number; open: boolean; bookId?:string; draft?: {id:string; body:string; state:string; receipt?:string}
  }> {
    return (await this.request('/tv/live', change, 6000, signal, undefined, change.action === 'dismiss')).json()
  }

  async presentOnTv(text: string, book: string, signal: AbortSignal): Promise<{reply: string}> {
    return (await this.request('/tv/present', {text,book}, 205_000, signal)).json()
  }

  async presentChapter(text: string, kind: ChapterVisual, reading: ReadingPacket, signal: AbortSignal): Promise<{reply: string; guide?: string}> {
    return (await this.request('/tv/chapter', {text,kind,reading}, 205_000, signal)).json()
  }

  async tvGuide(token: string, update: {complete?: number; stop?: boolean; playing?:number}, signal?: AbortSignal): Promise<{
      done?: boolean; waiting?: boolean; step?: number; text?: string; quote?: string; position?: number;
      source?: Pick<VaultNote,'title'|'chapter'|'edition'> & {libraryOffsets?:boolean}}> {
    return (await this.request('/tv/guide', {token,...update}, 5000, signal)).json()
  }

  async assistantOptions(): Promise<AssistantOptions> {
    return (await this.request('/assistant/options', undefined, 12000)).json()
  }

  async assistantName(name?: string): Promise<string | null> {
    const response = await this.request('/assistant/profile',name === undefined ? undefined : {name},3500)
    return (await response.json() as {name:string | null}).name
  }

  async assistantHistory(query = '', before?: string, limit = 20, signal?: AbortSignal): Promise<ConversationPage> {
    const params = new URLSearchParams({limit:String(limit)})
    if (query) params.set('q',query)
    if (before) params.set('before',before)
    return (await this.request('/assistant/history?' + params,undefined,5000,signal)).json()
  }

  async saveAssistantTurn(turn: ConversationTurn) {
    await this.request('/assistant/history',turn,7000)
  }

  async sendDiagnostics(events: DiagnosticEvent[]) {
    await this.request('/diagnostics',{events},6000,undefined,undefined,true)
  }

  async startLiveVoice(sdp: string, signal: AbortSignal, duplex = false, client?: string): Promise<{id:string;sdp:string;duplex?:boolean}> {
    return (await this.request('/assistant/live',{sdp,duplex,client},24000,signal)).json()
  }

  async startVoiceReceiver(diagnostics=false){
    const {receiver}=await (await this.request('/assistant/audio-receiver',{diagnostics})).json()
    if(typeof receiver!=='string' || !/^[A-Za-z0-9_-]{43}$/.test(receiver))throw Error('Invalid audio listener')
    return this.url+'/assistant/audio-receiver/'+receiver
  }

  async voiceReply(text:string,signal:AbortSignal,locked=false){
    const {ticket,native}=await (await this.request('/assistant/voice-reply',{text,locked},10000,signal)).json()
    if(typeof ticket!=='string'||!/^[A-Za-z0-9_-]{43}$/.test(ticket))throw Error('Invalid voice reply')
    return {url:this.url+'/assistant/voice-media/'+ticket,ticket,native:native===true}
  }

  async voiceStatus(ticket:string,signal:AbortSignal):Promise<{state:string;route:string}>{
    return (await this.request('/assistant/voice-status/'+ticket,undefined,5000,signal)).json()
  }

  async cancelVoiceReply(ticket:string){
    await this.request('/assistant/voice-status/'+ticket,{},3500,undefined,undefined,true)
  }

  async speakLive(id: string, text: string, signal: AbortSignal) {
    await this.request('/assistant/live/' + encodeURIComponent(id) + '/speech',{text},16000,signal)
  }

  async sendLiveText(id: string, text: string, signal: AbortSignal) {
    await this.request('/assistant/live/' + encodeURIComponent(id) + '/input',{text},6000,signal)
  }

  async endLiveVoice(id: string) {
    await this.request('/assistant/live/' + encodeURIComponent(id) + '/end',{},4000,undefined,undefined,true)
  }

  async keepLiveVoice(id: string, signal: AbortSignal) {
    await this.request('/assistant/live/' + encodeURIComponent(id) + '/keepalive',{},5000,signal)
  }

  async quiz(passage: string, previous: string[], settings:QuizSettings, signal:AbortSignal): Promise<Quiz> {
    return (await this.request('/assistant', {task:'quiz',passage,thought:previous.join('\n'),...settings},115000,signal)).json()
  }

  async chapterQuiz(excerpts:string[], settings:QuizSettings, signal:AbortSignal):Promise<Quiz[]> {
    const response = await this.request('/assistant/chapter-quiz',{excerpts,...settings},315000,signal)
    return (await response.json()).questions
  }

  async polishNote(passage:string, thought:string, model?:string, signal?:AbortSignal):Promise<{body:string;suggestion:string;citation:string}> {
    return (await this.request('/assistant',{task:'note-polish',passage,thought,model},110000,signal)).json()
  }

  async discuss(passage: string, thought: string, model?: string): Promise<string> {
    return (await (await this.request('/assistant', {task: 'discuss', passage, thought, model}, 115000)).json()).reply
  }

  async readingTurn(task: ReadingTask, passage: string, thought: string, settings: QuizSettings, signal: AbortSignal): Promise<ReadingReply> {
    const response = await this.request('/assistant', {task, passage, thought, ...settings}, 110000, signal)
    return response.json()
  }

  async startReaderTools(query: string, context: ReaderToolState, model: string | undefined, signal: AbortSignal, intent?:ReaderIntent): Promise<{token:string}> {
    return (await this.request('/assistant/tool-turn',{query,context,model,intent},6000,signal)).json()
  }

  async readerTools(token:string, data:{call?:string;result?:ReaderToolResult}, signal:AbortSignal):Promise<ReaderToolsExchange> {
    return (await this.request('/assistant/tool-turn/' + encodeURIComponent(token),data,14000,signal)).json()
  }

  async cancelReaderTools(token:string) {
    await this.request('/assistant/tool-turn/' + encodeURIComponent(token),{cancel:true},2500,undefined,undefined,true)
  }

  async readingActions(state: string, text: string, model: string | undefined, signal: AbortSignal): Promise<{actions: ReaderVoiceAction[]; clarification?: string}> {
    const response = await this.request('/assistant',{task:'reader-action',passage:state,thought:text,model},18000,signal)
    return response.json()
  }

  async transcribeAssistant(audio: ArrayBuffer, signal: AbortSignal): Promise<string> {
    const response = await this.request('/assistant/transcribe', audio, 27000, signal)
    return (await response.json() as {text: string}).text
  }

  async library() {
    return await (await this.request('/library', undefined, 12000)).json() as CatalogEntry[]
  }

  async voiceQuery(audio: ArrayBuffer, signal: AbortSignal) {
    const response = await this.request('/voice-search', audio, 27000, signal)
    return (await response.json() as {query: string}).query.trim()
  }

  async book(entry: CatalogEntry, signal?: AbortSignal, progress?: (received: number, total: number) => void, preparing?: () => Promise<void>) {
    const path = '/books/' + encodeURIComponent(entry.id) + '?format=reader'
    const key = this.transferKey(entry)
    const {bytes,edition} = await transferBook(key, (start,end) =>
      this.request(path, undefined, 45000, signal, 'bytes=' + start + '-' + end), signal, progress)
    await preparing?.()
    signal?.throwIfAborted()
    return {...await prepareBook(bytes,entry.title+'.epub',signal), kavitaId: entry.id, source: this.url, edition}
  }

  private transferKey(entry: CatalogEntry) { return 'reader-download-v1:' + this.url + '/' + entry.id }
  async finishBookTransfer(entry: CatalogEntry) { await cached.remove(this.transferKey(entry)).catch(() => {}) }

  async publishWidget(frame:WidgetReading){
    await this.request('/widget/reading',frame,8000)
  }

  async cover(id: string) {
    return await (await this.request('/covers/' + encodeURIComponent(id))).blob()
  }

  async position(book: Book): Promise<GatewayProgress> {
    return await (await this.request('/progress/' + encodeURIComponent(book.kavitaId!), undefined, 3500)).json()
  }

  async recentPosition(): Promise<Locator | undefined> {
    const response = await this.request('/resume', undefined, 8000)
    if (response.status !== 204) return await response.json() as Locator
  }

  async checkpoint(locator: Locator): Promise<Locator> {
    return await (await this.request('/progress/' + encodeURIComponent(locator.id), locator)).json()
  }

  async sendMirror(frame: Omit<Mirror, 'time'>) {
    await this.request('/session', frame, 1800)
  }

  async mirror(after: string, signal: AbortSignal): Promise<Mirror | null> {
    const response = await this.request('/session?after=' + encodeURIComponent(after), undefined, 10000, signal)
    return response.status === 204 ? null : await response.json()
  }
}
import type { ChapterVisual, ReadingPacket } from './chapter-companion'
