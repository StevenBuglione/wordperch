import { indexedStore } from './indexed-store'
import { Gateway, GatewayError } from './kavita'

export type Anchor = {edition: string; title: string; chapter: string; quote: string; position: number}
export type NoteEdits = {original?:string; suggestedFrom?:string; suggestion?:string; citation?:string; structured?:boolean; headline?:string; bookId?:string}
export type VaultNote = Anchor & NoteEdits & {id: string; created: number; text: string; revision: string}
export type LocalNote = VaultNote & {scope: string; operation: string; pending?: boolean; recording?: boolean; recordedAt?: number;
  model?:string; audio?: Blob; remote?: VaultNote | null; issue?: string; external?: boolean}
export type Quiz = {question: string; choices: string[]; answer: number; evidence: string}
export const quizDifficulties = {
  easy: {label: 'Easy', description: 'Recall facts stated in the passage'},
  standard: {label: 'Standard', description: 'Check your understanding'},
  hard: {label: 'Hard', description: 'Infer relationships and consequences'},
} as const
export type QuizDifficulty = keyof typeof quizDifficulties
export type AssistantOptions = {enabled: boolean; defaultModel: string | null; models: string[]}
export type QuizSettings = {model?: string; difficulty: QuizDifficulty}
const cliProviders: Record<string,string> = {codex:'Codex', claude:'Claude', copilot:'Copilot', agy:'Antigravity'}
export function modelLabel(id: string) {
  const match = /^cli:([^:]+):(.+)$/.exec(id)
  return match && cliProviders[match[1]] ? `${cliProviders[match[1]]} · ${match[2] === 'default' ? 'Default' : match[2]}` : id
}
const activeRecordings = new Set<string>()
const access = indexedStore('wordperch-notebook', 'notes', {keyPath: ['scope', 'id']})

async function update(scope: string, id: string, change: (old?: LocalNote) => LocalNote | undefined) {
  await access('readwrite', store => {
    const read = store.get([scope, id])
    read.onsuccess = () => {
      const next = change(read.result)
      if (next) store.put(next)
      else store.delete([scope, id])
    }
    return read
  })
}

export async function listNotes(scope: string): Promise<LocalNote[]> {
  const notes = await access('readonly', store => store.getAll(IDBKeyRange.bound([scope, ''], [scope, '\uffff'])))
  return (notes as LocalNote[]).sort((a, b) => b.created - a.created)
}

export function createNotebook(server: () => Gateway | null, changed: () => void) {
  let running = false
  let again = false
  let retry: number | undefined
  const scope = () => server()?.url ?? 'local'
  const refresh = () => { changed(); void sync() }
  function create(anchor: Anchor, text: string): LocalNote {
    const {edition, title, chapter, quote, position} = anchor
    return {edition, title, chapter, quote, position, id: crypto.randomUUID(), scope: scope(), operation: crypto.randomUUID(), created: Date.now(),
      revision: '', text, pending: true}
  }
  async function sync() {
    const api = server()
    if (!api || !navigator.onLine) return
    if (running) { again = true; return }
    running = true
    let dirty = false
    try {
      const pending = await listNotes(api.url)
      for (const entry of pending) {
        if (!entry.pending || activeRecordings.has(entry.id) || (entry.recording && Date.now()-(entry.recordedAt ?? entry.created)<150000) || entry.remote !== undefined || !entry.text && !entry.audio?.size) continue
        try {
          if (entry.audio && !entry.text) {
            const status = await api.recordingStatus(entry.id)
            if (status === 'missing') await api.uploadRecording(entry)
            if (status === 'failed' && !entry.issue) {
              await update(api.url, entry.id, old => old?.operation === entry.operation ? {...old,issue:'Transcription failed. Retry from the notebook.'} : old)
              dirty = true
            }
            continue
          }
          const saved = await api.saveNote(entry)
          await update(api.url, entry.id, old => old?.operation === entry.operation ?
            {...saved, scope: api.url, operation: entry.operation} : old)
          dirty = true
        } catch (error) {
          if (error instanceof GatewayError && error.status === 409) {
            await update(api.url, entry.id, old => old?.operation === entry.operation ? {...old, remote: error.note ?? null} : old)
            dirty = true
          } else if (error instanceof GatewayError && error.message !== entry.issue) {
            await update(api.url, entry.id, old => old?.operation === entry.operation ? {...old, issue: error.message} : old)
            dirty = true
          }
        }
      }
      const remote = await api.notes()
      const local = await listNotes(api.url)
      const known = new Map(local.map(n => [n.id, n]))
      for (const item of remote) {
        const old = known.get(item.id)
        known.delete(item.id)
        if (old?.pending && old.audio && !old.text) {
          await update(api.url,item.id,current => current?.operation === old.operation ?
            {...item,scope:api.url,operation:old.operation} : current)
          dirty = true
          continue
        }
        if (old?.pending || old?.revision === item.revision) continue
        await update(api.url, item.id, n => n?.pending ? n : {...item, scope: api.url, operation: '', external: true})
        dirty = true
      }
      for (const n of known.values()) {
        if (!n.pending) { await update(api.url, n.id, old => old?.pending ? old : undefined); dirty = true }
      }
    } catch { /* Offline and expired sessions leave queued notes intact. */ }
    finally {
      running = false
      if (dirty) changed()
      if (again) { again = false; window.clearTimeout(retry); retry = window.setTimeout(sync, 200) }
    }
  }
  return {
    scope, sync,
    async save(anchor: Anchor, text: string, existing?: LocalNote, edits?:NoteEdits, queuedId?:string) {
      const note = existing ?? create(anchor, text)
      if (queuedId) note.id = queuedId
      await update(note.scope, note.id, old => ({...(old ?? note), ...edits, text, revision: note.revision, issue: undefined,
        operation: queuedId ?? crypto.randomUUID(), pending: true}))
      refresh()
      return note.id
    },
    async retry(note: LocalNote) {
      const api=server()
      if(!api || !note.audio || api.url !== note.scope)throw new Error('Reconnect to retry transcription.')
      await api.uploadRecording(note)
      await update(note.scope,note.id,old => old ? {...old,issue:undefined} : old)
      refresh()
    },
    async resolve(note: LocalNote, keepDraft: boolean) {
      if (keepDraft) await this.save(note, note.text)
      await update(note.scope, note.id, old => old?.operation !== note.operation ? old :
        note.remote ? {...note.remote, operation: '', scope: note.scope, external: true} : undefined)
      refresh()
    },
    async begin(anchor: Anchor, model?:string) {
      const note = {...create(anchor, ''),model}
      activeRecordings.add(note.id)
      try { await update(note.scope, note.id, () => ({...note, recording: true})) }
      catch (error) { activeRecordings.delete(note.id); throw error }
      return note
    },
    async append(note: LocalNote, bytes: Uint8Array<ArrayBuffer>) {
      await update(note.scope, note.id, old => old ? {...old, recordedAt: Date.now(), audio: new Blob([...(old.audio ? [old.audio] : []), bytes])} : old)
    },
    release(note: LocalNote) { activeRecordings.delete(note.id); refresh() },
    async finish(note: LocalNote) {
      await update(note.scope, note.id, old => old?.audio?.size ? {...old, recording: false} : undefined)
      activeRecordings.delete(note.id)
      refresh()
    },
  }
}
