import { isInterruptedStorage } from './indexed-store'
import { createRoot } from 'react-dom/client'
import { isSentenceEnd, type ReadingWords } from './words'
import type { Book, BookChapter } from './library'
import { GatewayError, type Gateway } from './kavita'
import type { HeadsetFrame } from './app'
import { createNotebook, listNotes, modelLabel, quizDifficulties, type Anchor, type AssistantOptions, type LocalNote, type QuizDifficulty, type QuizSettings } from './notebook'
import { prepareQuiz, quizTextPages, type QuizItem } from './chapter-quiz'
import { NotebookPanel, type NotebookPage, type NotebookView } from './notebook-panel'
import type { HeadsetView } from './headset-selection'

export function passageFor(book: Book, words: ReadingWords, index: number, chapter?: BookChapter) {
  const tokens = words.tokens
  const first = chapter?.startIndex ?? 0
  let start = index, end = index
  const sentenceEnd = (i: number) => isSentenceEnd(tokens[i].text, tokens[i + 1]?.text)
  while (start > first && index - start < 65 && !sentenceEnd(start - 1) &&
    !book.text.slice(tokens[start - 1].end,tokens[start].start).includes('\n')) start--
  const limit = Math.min(tokens.length, first + (chapter?.wordCount ?? tokens.length))
  while (end + 1 < limit && end - index < 65 && !sentenceEnd(end) &&
    !book.text.slice(tokens[end].end,tokens[end + 1].start).includes('\n')) end++
  const quote = book.text.slice(tokens[start].start,tokens[end].end).slice(0,4000)
  const anchor: Anchor = {edition: book.edition || book.id, title: book.title, chapter: chapter?.title || book.title,
    quote, position: tokens[start].start}
  const cutoff = tokens[index].end
  const chapterStart = tokens[first].start
  const excerptStart = chapterStart
  return {anchor, source: book.text.slice(excerptStart, cutoff), excerptStart, chapterStart, cutoff}
}
type Context = ReturnType<typeof passageFor>
type Hooks = {gateway: () => Gateway | null; agentName: () => string; context: () => Context | undefined; pause: () => void;
  show: () => void; seek: (char: number, note?: Anchor) => Promise<void> | void; next: () => void; glasses: () => boolean;
  review: (glasses: boolean) => void; visual: (glasses: boolean, kind: 'recap'|'characters') => void}

function lines(value: string, width = 31) {
  const rows: string[] = []
  for (const word of value.split(/\s+/)) {
    if (rows.length && rows[rows.length - 1].length + word.length < width) rows[rows.length - 1] += ' ' + word
    else rows.push(word)
  }
  return rows
}

export function readerNotebook(hooks: Hooks) {
  const dialog = document.getElementById('notebook-sheet') as HTMLDialogElement
  const root = createRoot(document.getElementById('notebook-content')!)
  let state: NotebookView = {page: 'closed', notes: [], message: ''}
  let context: Context | undefined
  let pane: 'note'|'original'|'passage'|'correction'|undefined
  let turn = 0, selection = 0, offset = 0
  let recording: LocalNote | undefined
  let handsFreeRecording = false
  let annotation = false
  let phone = false
  let wholeNotebook = false
  let afterBoundary = false
  let nextChapter = false
  let questions:QuizItem[] = []
  let quizRequest:AbortController | undefined
  let quizPage = 0
  let quizMenu = false
  let savedID = ''
  const store = createNotebook(hooks.gateway, () => { void reload().catch(() => {}) })
  const defaultSettings: QuizSettings = {difficulty:'standard'}
  type QuizPicker = 'model' | 'difficulty'
  let quizPicker: QuizPicker | undefined
  let settings = defaultSettings
  let catalogScope: string | undefined
  let catalog: AssistantOptions | undefined
  let legacyGateway = false
  let optionsRequest: {scope: string; promise: Promise<void>} | undefined
  let optionsIssue: string | undefined

  function readPreference<T>(key: string, fallback: T): T {
    try { return JSON.parse(localStorage.getItem(key) ?? 'null') ?? fallback } catch { return fallback }
  }

  function rememberPreference(key: string, value: unknown) {
    try { localStorage.setItem(key,JSON.stringify(value)) } catch { /* Keep the current selection in memory. */ }
  }

  function saveSettings(next: QuizSettings) {
    settings = next
    if (catalogScope) rememberPreference('wordperch.quiz-settings:' + catalogScope, settings)
  }

  function assistantSettings() {
    const scope = hooks.gateway()?.url
    return scope === catalogScope ? settings : readPreference<QuizSettings>('wordperch.quiz-settings:' + scope, defaultSettings)
  }

  function refreshOptions() {
    const gate = hooks.gateway()
    const scope = gate?.url
    if (catalogScope !== scope) {
      catalogScope = scope
      settings = readPreference('wordperch.quiz-settings:' + scope,defaultSettings)
      catalog = readPreference('wordperch.assistant-options:' + scope,undefined)
      legacyGateway = false
      optionsIssue = undefined
    }
    if (!gate) {
      optionsIssue = 'Connect your Wordperch gateway to load AI models.'
      draw()
      return
    }
    if (optionsRequest?.scope === scope) { draw(); return }
    const promise = gate.assistantOptions().then(result => {
      if (scope !== catalogScope || scope !== hooks.gateway()?.url) return
      catalog = result
      legacyGateway = false
      rememberPreference('wordperch.assistant-options:' + scope,result)
      optionsIssue = result.enabled ? undefined : 'Set up an AI endpoint on your Wordperch server.'
      if (settings.model && !result.models.includes(settings.model)) {
        saveSettings({...settings,model:undefined})
        optionsIssue = 'The previous model is unavailable. Using the server default.'
      }
    }).catch(error => {
      if (scope !== catalogScope || scope !== hooks.gateway()?.url) return
      if (error instanceof GatewayError && error.status === 404) {
        legacyGateway = true
        catalog = undefined
        saveSettings(defaultSettings)
        optionsIssue = 'Update your gateway to change the model or difficulty.'
      } else optionsIssue = 'Could not refresh models. Saved choices are available.'
    }).finally(() => {
      if (optionsRequest?.promise !== promise) return
      optionsRequest = undefined
      draw()
    })
    optionsRequest = {scope:gate.url,promise}
    draw()
  }
  const models = () => catalog?.models ?? []
  const modelName = () => modelLabel(settings.model || catalog?.defaultModel || 'Server default')
  const difficulties = Object.keys(quizDifficulties) as QuizDifficulty[]

  function setupQuiz() {
    if (!context) return
    turn++
    quizRequest?.abort()
    questions = []
    quizMenu = false
    quizPage = 0
    quizPicker = undefined
    selection = offset = 0
    state = {...state,page:'quiz-setup',quiz:undefined,answer:undefined,message:'',busy:false}
    refreshOptions()
  }

  function draw() {
    if (state.page === 'closed') { if (dialog.open) dialog.close() }
    else if (phone) {
      dialog.dataset.layout = annotation && (state.page === 'compose' || state.page === 'detail') ? 'annotation' : 'page'
      root.render(<NotebookPanel agentName={hooks.agentName()} view={{...state,ai:{settings,models:models(),defaultModel:catalog?.defaultModel ?? undefined,
        loading:optionsRequest?.scope === catalogScope && optionsRequest !== undefined,issue:optionsIssue,legacy:legacyGateway}}} run={(cmd, value) => { void run(cmd,value).catch(fail) }} />)
      if (!dialog.open) dialog.showModal()
    }
    document.querySelectorAll('.word.annotated').forEach(n => n.classList.remove('annotated'))
    if (state.page === 'compose' && state.anchor) {
      const active = state.anchor
      document.querySelectorAll<HTMLElement>('#page [data-offset]').forEach(n => {
        const pos = Number(n.dataset.offset)
        if (pos >= active.position && pos < active.position + active.quote.length) n.classList.add('annotated')
      })
    }
    if (hooks.glasses() && !phone) hooks.show()
  }
  function fail(error: unknown) {
    if (isInterruptedStorage(error)) {
      const generation = turn
      window.setTimeout(() => { if (generation === turn) void reload().catch(() => {}) }, 2000)
      state = {...state, busy: false, message: 'Reconnecting to saved notes…'}
      draw()
      return
    }
    state = {...state, busy: false, message: error instanceof Error ? error.message : 'Please try again.'}
    draw()
  }
  async function reload() {
    const scope = store.scope()
    let notes: LocalNote[]
    try { notes = await listNotes(scope) }
    catch (error) {
      const api = hooks.gateway()
      if (!isInterruptedStorage(error) || !api || !navigator.onLine) throw error
      const remote = await api.notes()
      const merged = new Map(state.notes.filter(note => note.pending).map(note => [note.id, note]))
      for (const entry of remote) {
        if (!merged.has(entry.id)) merged.set(entry.id, {...entry, scope, operation: '', external: true})
      }
      notes = [...merged.values()].sort((a,b) => b.created-a.created)
    }
    if (scope !== store.scope() || state.page === 'closed') return
    if (state.message === 'Reconnecting to saved notes…') state = {...state, message: ''}
    const filtered = wholeNotebook || !context ? notes : notes.filter(n => n.edition === context?.anchor.edition)
    const found = filtered.find(n => n.id === state.selected?.id)
    // An edit form must keep the revision it opened on, even if an external edit arrives.
    state = {...state, notes: filtered, selected: state.page === 'compose' ? state.selected : found}
    if (state.page === 'detail' && !found) state = {...state,page:'list'}
    if (state.page === 'message' && savedID) {
      const n = filtered.find(item => item.id === savedID)
      if (n && !n.pending) state = {...state,message:'Synced to vault'}
    }
    draw()
  }
  function close() {
    turn++
    quizRequest?.abort()
    afterBoundary = false
    pane = undefined
    savedID = ''
    state = {page:'closed', notes:[],message:''}
    draw()
  }
  dialog.addEventListener('cancel', e => {e.preventDefault(); close()})
  function start(page: NotebookPage, onPhone: boolean) {
    context = hooks.context()
    quizRequest?.abort()
    pane = undefined
    hooks.pause()
    turn++
    phone = onPhone
    annotation = page === 'compose'
    quizPicker = undefined
    savedID = ''
    selection = offset = 0
    const available = Boolean(context) || page === 'list'
    state = {page:available ? page : 'message',notes:[],anchor:wholeNotebook && page === 'list' ? undefined : context?.anchor,
      message:available ? '' : 'Open a book to use this passage.'}
    draw()
    void reload().catch(fail)
    void store.sync()
  }
  function showQuestion(index:number) {
    selection = offset = quizPage = 0
    quizMenu = false
    state = {...state,page:'quiz',questionNumber:index+1,questionCount:questions.length,
      quiz:questions[index].quiz,answer:undefined,busy:false,message:''}
    draw()
  }

  async function quiz() {
    if (!context) return
    quizRequest?.abort()
    const request = new AbortController()
    quizRequest = request
    const token = ++turn
    annotation = false
    state = {...state,page:'quiz',questionNumber:undefined,questionCount:undefined,selected:undefined,
      quiz:undefined,answer:undefined,busy:true,message:'Preparing all quiz questions…'}
    selection = offset = quizPage = 0
    quizMenu = false
    draw()
    try {
      const ready = await prepareQuiz(context,hooks.gateway(),settings,catalog?.defaultModel,request.signal)
      if (token !== turn || request.signal.aborted) return
      questions = ready
      showQuestion(0)
    } catch(error) { if (token === turn && !request.signal.aborted) fail(error) }
    finally { if (quizRequest === request) quizRequest = undefined }
  }

  async function run(cmd: string, value?: string) {
    if (cmd === 'close') { close(); return }
    const n = state.selected
    if (cmd === 'list' || cmd === 'compose') { start(cmd, phone); return }
    if (cmd === 'quiz') {setupQuiz();return}
    if (cmd === 'review') {const glasses = !phone; close(); hooks.review(glasses); return}
    if (cmd === 'recap' || cmd === 'characters') {const glasses = !phone; close(); hooks.visual(glasses,cmd); return}
    if (cmd === 'start-quiz') {
      if (optionsRequest && !catalog && navigator.onLine) {
        const token = turn
        await optionsRequest.promise
        if (token !== turn) return
      }
      void quiz()
      return
    }
    if (cmd === 'retry-quiz') {void quiz();return}
    if (cmd === 'ai-model' && (!value || models().includes(value))) {
      saveSettings({...settings,model:value || undefined})
    }
    if (cmd === 'quiz-difficulty' && difficulties.includes(value as QuizDifficulty)) {
      saveSettings({...settings,difficulty:value as QuizDifficulty})
    }
    if (cmd === 'another' && state.answer !== undefined && (state.questionNumber ?? 0) < questions.length) {
      showQuestion(state.questionNumber!)
      return
    }
    if (cmd === 'continue') {const advance = afterBoundary; close(); if (advance) hooks.next();return}
    if (cmd === 'answer' && state.quiz && state.answer === undefined && (value === '0' || value === '1')) {
      state = {...state,answer:Number(value)}
      selection = offset = quizPage = 0
      quizMenu = false
    }
    if (cmd === 'select') {
      pane = undefined; selection = 0
      const note = state.notes.find(item => item.id === value)
      if (note) {
        state = {...state,page:'detail',selected:note,anchor:note,reply:undefined,message:''}
        if (phone) refreshOptions()
      }
      offset=0
    }
    if ((cmd === 'accept-correction' || cmd === 'keep-note') && n && n.text === n.suggestedFrom && n.suggestion && n.remote === undefined) {
      const body = cmd === 'accept-correction' ? n.suggestion : n.text
      await store.save(n,body,n,{suggestedFrom:'',suggestion:'',citation:''})
      state={...state,selected:{...n,text:body,suggestedFrom:'',suggestion:'',citation:'',pending:true}}
      pane=undefined; selection=offset=0
    }
    if (cmd === 'retry' && n) {await store.retry(n);return}
    if (cmd === 'edit' && n && !n.audio && !n.recording) state = {...state,page:'compose',anchor:n,message:''}
    if (cmd === 'save' && state.anchor && value?.trim()) {
      const id = await store.save(state.anchor,value.trim(),n)
      const notes = await listNotes(store.scope())
      state = {...state,page:'detail',notes:notes.filter(item=>item.edition===state.anchor?.edition),
        selected:notes.find(item=>item.id===id),message:''}
      if (phone) refreshOptions()
      else draw()
      return
    }
    if (cmd === 'passage' && n) {await hooks.seek(n.position,n);close();return}
    if (cmd === 'evidence' && state.quiz && context) {
      const pos = context.source.indexOf(state.quiz.evidence,questions[(state.questionNumber ?? 1)-1]?.sourceStart ?? 0)
      if (pos >= 0) {const char = context.excerptStart + pos; close();hooks.seek(char)}
      return
    }
    if ((cmd === 'both' || cmd === 'remote') && n) {await store.resolve(n,cmd === 'both');start('list',phone);return}
    if (cmd === 'discuss' && n) {
      const api = hooks.gateway()
      if (!api) throw new Error('Connect your Wordperch gateway to discuss this note.')
      const token = ++turn
      state = {...state,busy:true,message:'Thinking…'};draw()
      const reply = await api.discuss(n.quote,n.text,settings.model)
      if (token !== turn) return
      state = {...state,busy:false,message:'',reply}
    }
    if (cmd === 'reflection' && n && state.reply) {
      await store.save(n,n.text + '\n\n## AI-assisted reflection\n\n' + state.reply,n)
      state={...state,reply:undefined}
    }
    draw()
  }
  const bounded = (i: number,max: number) => Math.min(Math.max(0,max), Math.max(0,i))
  function setupChoices(): {label: string; cmd: string; value?: string; current?: boolean}[] {
    if (quizPicker === 'model') return [
      {label: catalog?.defaultModel ? `Default (${modelLabel(catalog.defaultModel)})` : 'Server default',cmd:'ai-model',value:'',current:!settings.model},
      ...models().map(model => ({label:modelLabel(model),cmd:'ai-model',value:model,current:settings.model === model})),
      {label:'Back',cmd:'picker-back'},
    ]
    if (quizPicker === 'difficulty') return [
      ...difficulties.map(value => ({label:quizDifficulties[value].label,cmd:'quiz-difficulty',value,current:value === settings.difficulty})),
      {label:'Back',cmd:'picker-back'},
    ]
    return [
      {label:`Quiz with ${hooks.agentName()}`,cmd:'start-quiz'},
      ...(!legacyGateway ? [{label:`Difficulty: ${quizDifficulties[settings.difficulty].label}`,cmd:'pick-difficulty'},
        {label:`AI: ${modelName()}`,cmd:'pick-model'}] : []),
      {label:'Back to reading',cmd:'close'},
    ]
  }

  function noteActions() {
    const n=state.selected
    return [{label:'Read full note',pane:'note' as const}, {label:'Attached passage',pane:'passage' as const},
      ...(n?.original?[{label:'Original dictation',pane:'original' as const}]:[]),
      ...(n?.suggestion && n.text===n.suggestedFrom && n.remote===undefined ? [{label:'Review correction',pane:'correction' as const}]:[]),
      {label:'Back to notebook',pane:undefined}]
  }
  function quizActions() {
    return [...((state.questionNumber ?? 0)<questions.length?['Next question']:[]),'Read answer again','Open passage','Continue reading']
  }

  function quizPages(q:QuizItem['quiz']):{title:string;body:string;choice?:number}[] {
    if (state.answer === undefined) {
      return [{title:'Question',text:q.question,choice:undefined},...q.choices.map((choice,index)=>({title:`Choice ${index === 0 ? 'A' : 'B'}`,text:choice,choice:index}))]
        .flatMap(({text,title,choice})=>quizTextPages(text).map((body,index,pages)=>({title,body,choice:index===pages.length-1 ? choice : undefined})))
    }
    const title = state.answer === q.answer ? 'Correct' : 'Correct answer'
    return [...quizTextPages(q.choices[q.answer]).map(body=>({title,body})),
      ...quizTextPages(q.evidence).map(body=>({title:'Supporting quotation',body}))]
  }

  function paneText() {
    const n=state.selected
    if(pane==='correction')return [n?.suggestion,n?.citation && '“'+n.citation+'”'].filter(Boolean).join(' ')
    return (pane==='passage'?n?.quote:pane==='original'?n?.original:n?.text)||''
  }
  function paneTitle(){return ({note:'Full note',original:'Original dictation',passage:'Attached passage',correction:'Suggested correction'} as const)[pane!]}
  function boundaryChoices() {
    return [nextChapter ? 'Start next chapter' : 'Finish book','Chapter recap on TV','Characters on TV','Review chapter','Quiz me']
  }
  function headsetView(): HeadsetView | undefined {
    if (phone || state.page === 'closed') return
    const title = frame()?.word ?? 'Notebook'
    let choices: string[] = []
    if (pane) choices=pane==='correction'?['Use correction','Keep my note','Back']:['Back']
    else if (state.page === 'list') choices = state.notes.map(note => (note.headline || note.text || 'Voice recording').slice(0,100))
    else if (state.page === 'detail') choices = noteActions().map(a=>a.label)
    else if (state.page === 'boundary') choices = boundaryChoices()
    else if (state.page === 'quiz-setup') choices = setupChoices().map(row => row.label)
    else if (state.page === 'quiz' && state.quiz) choices = state.answer === undefined ? state.quiz.choices
      : quizActions()
    else if (state.page === 'quiz') choices = [state.busy ? 'Cancel' : 'Quiz settings']
    const description = pane ? paneText() : state.page === 'quiz' ? state.quiz?.question : state.page === 'detail' ? state.selected?.text : undefined
    return {title,choices,selected:bounded(selection,choices.length-1),description}
  }

  function frame(): HeadsetFrame | undefined {
    if (phone || state.page === 'closed') return
    const v = state, q = v.quiz
    if (pane) {
      const list=lines(paneText())
      const options=pane==='correction'?['Use correction','Keep my note','Back']:undefined
      offset=bounded(offset,list.length-(options?2:4))
      const body=list.slice(offset,offset+(options?2:4))
      const status=options?'Scroll through review · Tap to choose':'Scroll to read · Tap to return'
      return {word:paneTitle(),lines:body,status,design:{scope:v.selected?.chapter||context?.anchor.chapter,title:paneTitle(),body:body.join(' '),
        options:options?.map(label=>({label})),selection,foot:status}}
    }
    if (v.page === 'list') {
      selection = bounded(selection,v.notes.length - 1)
      const first = Math.floor(selection/4)*4
      return {word:'Notebook',lines:v.notes.length ? v.notes.slice(first,first+4).map((n,i) =>
        (first+i===selection?'› ':'  ')+(n.text || 'Voice recording')) : [wholeNotebook || !context ? 'No notes saved yet.' : 'No notes for this book yet.'],status:v.notes.length ? 'Scroll to browse · Tap to open' : 'Tap to return'}
    }
    if (v.page === 'detail' && v.selected) {
      const n=v.selected, title=n.external?'Updated in vault':n.chapter
      return {word:title,lines:lines(n.text||'Voice recording').slice(0,4),status:'Scroll to choose · Tap to open',design:{
        scope:n.title,title,body:n.text||'Voice recording',options:noteActions(),selection,foot:'Scroll to choose · Tap to open'}}
    }
    if (v.page === 'boundary') {
      const first = Math.max(0,Math.min(selection - 1,boundaryChoices().length-3))
      return {word:'Chapter complete',lines:[v.anchor?.chapter ?? '',
        ...boundaryChoices().slice(first,first+3).map((label,index) =>
          (selection === first+index ? '› ' : '  ') + label)],status:'Scroll to choose · Tap to open'}
    }
    if (v.page === 'quiz-setup') {
      const rows = setupChoices()
      selection = bounded(selection, rows.length - 1)
      const first = Math.floor(selection/4)*4
      const header = quizPicker === 'model' ? 'AI model' : quizPicker === 'difficulty' ? 'Quiz difficulty' : 'Chapter quiz'
      return {word:header,lines:rows.slice(first,first+4).map((row,i) =>
        (selection === first+i ? '› ' : '  ') + row.label + (row.current ? ' ✓' : '')),
        status:quizPicker === 'model' && optionsRequest ? 'Loading models…' : 'Scroll to choose · Tap to select'}
    }
    if (v.page === 'quiz' && q) {
      const scope = `Question ${v.questionNumber} of ${v.questionCount} · ${v.anchor?.chapter ?? ''}`
      if (quizMenu) {
        const options = quizActions().map(label=>({label}))
        const title = v.questionNumber === v.questionCount ? 'Quiz complete' : 'Answer reviewed'
        return {word:title,status:'Scroll to choose · Tap to select',design:{scope,title,options,selection}}
      }
      const pages = quizPages(q)
      const page = pages[quizPage]
      const hint = v.answer === undefined
        ? page.choice === undefined ? (page.title === 'Question' ? 'Tap or swipe down for choices' : 'Swipe or tap to read on') : `Tap to choose ${page.choice === 0 ? 'A' : 'B'}`
        : quizPage+1 < pages.length ? 'Swipe or tap to read on' : 'Swipe down or tap for next steps'
      const foot = `${quizPage+1}/${pages.length} · ${hint}`
      return {word:page.title,lines:page.body.split('\n'),status:foot,design:{kind:'text-page',scope,title:page.title,body:page.body,foot}}
    }
    if (recording && v.message==='Listening…')
      return {word:'Listening…',lines:lines(recording.quote).slice(0,3),status:handsFreeRecording ? 'Pause to save · Tap to finish' : 'Tap to finish'}
    const msg = lines(v.message || 'Preparing…')
    if (v.page === 'quiz') {
      offset = bounded(offset, msg.length - 4)
      return {word:'Chapter quiz',lines:msg.slice(offset,offset+4),status:v.busy?'Tap to cancel':'Tap for quiz settings'}
    }
    return {word:msg.shift() || 'Your note',lines:msg,status:recording?'Tap to finish':v.busy?'Tap to cancel':'Tap to return'}
  }
  async function input(command:string) {
      if(phone || state.page==='closed')return false
      if (!['toggle','rewind','advance'].includes(command)) {close();return false}
      const dir=command==='rewind'?-1:1
      if(command!=='toggle'){
        if(pane==='correction'){
          const last= Math.max(0,lines(paneText()).length-2)
          if((dir>0 && offset<last)||(dir<0 && selection===0 && offset>0))offset=bounded(offset+dir,last)
          else selection=bounded(selection+dir,2)
        }else if(pane)offset=Math.max(0,offset+dir)
        else if(state.page==='detail')selection=bounded(selection+dir,noteActions().length-1)
        else if(state.page==='list') selection=bounded(selection+dir,state.notes.length-1)
        else if(state.page==='boundary') selection=bounded(selection+dir,boundaryChoices().length-1)
        else if(state.page==='quiz-setup') selection=bounded(selection+dir,setupChoices().length-1)
        else if(state.page==='quiz' && state.quiz) {
          if (quizMenu) {
            if (dir<0 && selection===0) quizMenu=false
            else selection = bounded(selection+dir,quizActions().length-1)
          } else {
            const last = quizPages(state.quiz).length-1
            if (dir>0 && state.answer!==undefined && quizPage===last) {quizMenu=true;selection=0}
            else quizPage = bounded(quizPage+dir,last)
          }
        }
        else offset=Math.max(0,offset+dir)
        draw();return true
      }
      if(pane){
        if(pane==='correction' && selection<2)await run(selection?'keep-note':'accept-correction')
        pane=undefined;selection=offset=0;draw();return true
      }
      if(state.page==='list' && state.notes.length)await run('select',state.notes[selection].id)
      else if(state.page==='detail'){
        pane=noteActions()[selection]?.pane;selection=offset=0
        if(pane)draw();else await run('list')
      }
      else if(state.page==='boundary')await run(['continue','recap','characters','review','quiz'][selection])
      else if(state.page==='quiz-setup') {
        const picked = setupChoices()[selection]
        if (!picked) return true
        if (picked.cmd === 'pick-model' || picked.cmd === 'pick-difficulty') {
          quizPicker = picked.cmd === 'pick-model' ? 'model' : 'difficulty'
          selection = Math.max(0,setupChoices().findIndex(row => row.current))
          draw()
        } else {
          if (quizPicker) {
            selection = quizPicker === 'model' ? 2 : 1
            quizPicker = undefined
          }
          await run(picked.cmd,picked.value)
          if (picked.cmd === 'picker-back') draw()
        }
      }
      else if(state.page==='quiz' && !state.quiz && !state.busy) setupQuiz()
      else if(state.page==='quiz' && state.quiz){
        const pages = quizPages(state.quiz)
        if (state.answer===undefined) {
          const choice = pages[quizPage].choice
          if (choice === undefined) {quizPage=bounded(quizPage+1,pages.length-1);draw()}
          else await run('answer',String(choice))
        } else if (!quizMenu) {
          if (quizPage+1<pages.length) quizPage++
          else {quizMenu=true;selection=0}
          draw()
        } else {
          const action = quizActions()[selection]
          if(action==='Read answer again'){quizPage=0;quizMenu=false;draw()}
          else await run(action==='Next question'?'another':action==='Open passage'?'evidence':'continue')
        }
      }
      else close()
      return true
  }
  return {
    selectedNote:()=>state.page==='detail'?state.selected:undefined, frame, sync:store.sync, close, active:()=>state.page!=='closed',headsetView,input,
    openAISettings() {
      close()
      phone = true
      annotation = false
      state = {page:'ai-settings',notes:[],message:''}
      refreshOptions()
    },
    async chooseForHeadset(index: number) {
      if (!headsetView()?.choices[index]) return false
      if (state.page==='quiz' && state.quiz) {
        if (state.answer===undefined) {await run('answer',String(index));return true}
        quizMenu = true
      }
      selection = index
      return input('toggle')
    },
    async backForHeadset() {
      if (!headsetView()) return false
      if(pane){pane=undefined;selection=offset=0;draw()}
      else if (state.page === 'detail') await run('list')
      else if (state.page === 'quiz-setup' && quizPicker) {
        quizPicker = undefined
        selection = 0
        draw()
      } else if (state.page==='quiz' && quizMenu) {quizMenu=false;draw()}
      else if (state.page === 'quiz') setupQuiz()
      else close()
      return true
    },
    feedbackForHeadset() {
      const {quiz,answer} = state
      if (!quiz || answer === undefined) return
      return quiz.answer === answer ? 'Correct.' : `The answer is ${quiz.choices[quiz.answer]}.`
    },
    assistantSettings, saveAssistantNote: (anchor: Anchor, text: string, edits?:import("./notebook").NoteEdits, queuedId?:string) => store.save(anchor,text,undefined,edits,queuedId),
    async open(page:'compose'|'list'|'quiz',onPhone:boolean,allBooks=false) {afterBoundary=false;wholeNotebook=allBooks || !hooks.context();start(page === 'quiz' ? 'quiz-setup' : page,onPhone);if(page==='quiz')setupQuiz()},
    boundary(hasNext:boolean) {wholeNotebook=false;afterBoundary=true;nextChapter=hasNext;start('boundary',!hooks.glasses());state={...state,next:hasNext};draw()},
    async prepare() {
      wholeNotebook=false
      start('message',false)
      if(!context)throw new Error('Open a book to dictate a note.')
      state={...state,message:'Opening microphone'};draw()
      recording=await store.begin(context.anchor,settings.model)
    },
    listening(handsFree = false) {handsFreeRecording = handsFree; state={...state,message:'Listening…'};draw()},
    append(bytes:Uint8Array<ArrayBuffer>) {if(!recording)throw new Error('Recording closed');return store.append(recording,bytes)},
    async finish(hasAudio:boolean) {
      const note=recording
      if(note)await store.finish(note)
      recording=undefined
      savedID=hasAudio ? note?.id ?? '' : ''
      state={...state,page:'message',message:hasAudio?'Saved on iPhone':'No audio received'}
      draw()
    },
    issue(message:string) {if(recording)store.release(recording);recording=undefined;state={...state,page:'message',message};draw()},
  }
}
