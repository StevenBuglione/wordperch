import { useState } from 'react'
import { Button } from '@astryxdesign/core/Button'
import { Selector } from '@astryxdesign/core/Selector'
import { VStack, HStack } from '@astryxdesign/core/Stack'
import { modelLabel, quizDifficulties, type Anchor, type LocalNote, type Quiz, type QuizSettings } from './notebook'

export type NotebookPage = 'closed' | 'compose' | 'list' | 'detail' | 'ai-settings' | 'quiz-setup' | 'quiz' | 'boundary' | 'message'
export type NotebookView = {page: NotebookPage; anchor?: Anchor; notes: LocalNote[]; selected?: LocalNote; quiz?: Quiz;
  answer?: number; questionNumber?: number; questionCount?: number; message: string; reply?: string; busy?: boolean; next?: boolean; ai?: {settings: QuizSettings; models: string[]; defaultModel?: string; loading: boolean; issue?: string; legacy: boolean}}
export type NotebookCommand = (name: string, value?: string) => void
export const noteStatus = (n: LocalNote) => n.remote !== undefined ? 'Conflicting edits' :
  n.issue || (n.pending ? 'Saved on iPhone · Waiting to sync' : n.external ? 'Updated in vault' : 'Synced to vault')

function NoteForm({text, submit}: {text: string; submit: (text: string) => void}) {
  const [value, set] = useState(text)
  return <form onSubmit={e => { e.preventDefault(); if (value.trim()) submit(value.trim()) }}>
    <label>Your note<textarea autoFocus rows={4} maxLength={32000} value={value} onChange={e => set(e.target.value)} /></label>
    <Button type="submit" variant="primary" label="Save note" isDisabled={!value.trim()} />
  </form>
}

function ModelPicker({ai, run}: {ai: NonNullable<NotebookView['ai']>; run: NotebookCommand}) {
  const label = ai.defaultModel ? `Server default (${modelLabel(ai.defaultModel)})` : 'Server default'
  return <Selector label="AI model" width="100%" value={ai.settings.model ?? ''} isLoading={ai.loading}
    options={[{value:'',label}, ...ai.models.map(value => ({value,label:modelLabel(value)}))]} hasSearch={ai.models.length > 8} onChange={value => run('ai-model',value ?? '')} />
}

export function NotebookPanel({view: v, run, agentName}: {view: NotebookView; run: NotebookCommand; agentName: string}) {
  const a = v.anchor, n = v.selected, q = v.quiz
  const label = {closed:'Notebook',compose:'Your note',list:'Notebook',detail:'Your note','ai-settings':'AI settings','quiz-setup':'Chapter quiz',quiz:'Chapter review',boundary:'Chapter complete',message:'Wordperch'}[v.page]
  return <VStack gap={2} className={"notebook-panel notebook-" + v.page}>
    <header><h2>{label}</h2><Button variant="ghost" label="Close" clickAction={() => run('close')} /></header>
    {a && <header className="note-book">{(v.page==='quiz' || v.page==='quiz-setup') ? <><small>{a.title}</small><h3>{a.chapter}</h3></> : <><h3>{a.title}</h3><small>{a.chapter}</small></>}</header>}
    {v.page === 'compose' && a && <><blockquote>{a.quote}</blockquote>
      <NoteForm key={n?.id || a.position} text={n?.text ?? ''} submit={value => run('save', value)} /></>}
    {v.page === 'list' && <>{v.notes.length ? <nav aria-label="Book notes">{v.notes.map(note =>
      <button className="notebook-row" key={note.id} onClick={() => run('select',note.id)}>
        <small>{a ? note.chapter : [note.title,note.chapter].join(" · ")}</small><strong>{note.text || 'Voice recording'}</strong><small>{noteStatus(note)}</small>
      </button>)}</nav> : <p>{a ? 'No notes saved for this book yet.' : 'No notes saved yet.'}</p>}
      {a && <HStack gap={1}><Button label="Take note" clickAction={() => run('compose')} /><Button label="Chapter quiz" variant="ghost" clickAction={() => run('quiz')} /></HStack>}</>}
    {v.page === 'detail' && n && <><p className="note-thought">{n.text || 'Voice recording'}</p><small>{noteStatus(n)}</small>
      <blockquote>{n.quote}</blockquote>
      {n.original && <details><summary>Original dictation</summary><p>{n.original}</p></details>}
      {n.suggestion && n.text===n.suggestedFrom && n.remote===undefined && <section aria-label="Suggested correction">
        <h3>Suggested correction</h3><p>{n.suggestion}</p><blockquote>{n.citation}</blockquote>
        <HStack gap={1}><Button label="Use correction" clickAction={()=>run('accept-correction')}/>
          <Button label="Keep my note" variant="ghost" clickAction={()=>run('keep-note')}/></HStack></section>}
      {n.audio && n.issue && <Button label="Retry transcription" clickAction={() => run('retry')} />}
      {n.remote !== undefined ? <><p>Vault version</p><p>{n.remote?.text ?? 'Deleted in the vault'}</p>
        <Button label="Keep both versions" clickAction={() => run('both')} />
        <Button label="Use vault version" clickAction={() => run('remote')} /></> :
        <><HStack gap={1}><Button label="Return to passage" variant="primary" clickAction={() => run('passage')} />
        <Button label="Edit" isDisabled={Boolean(n.audio || n.recording)} variant="ghost" clickAction={() => run('edit')} /></HStack>
        {v.ai && !v.ai.legacy && <ModelPicker ai={v.ai} run={run} />}
        <Button label="Talk it through" aria-label={`Talk it through with ${agentName}`} variant="ghost" isDisabled={v.busy || !n.text} clickAction={() => run('discuss')} />
        {v.reply && <><h3>{agentName}</h3><p>{v.reply}</p><Button label="Save reflection" clickAction={() => run('reflection')} /></>}</>}
      <Button label="Browse notebook" variant="ghost" clickAction={() => run('list')} /></>}
    {(v.page === 'quiz-setup' || v.page === 'ai-settings') && v.ai && <>
      {!v.ai.legacy && <><ModelPicker ai={v.ai} run={run} />
      <Selector label="Difficulty" width="100%" value={v.ai.settings.difficulty}
        options={Object.entries(quizDifficulties).map(([value,difficulty]) => ({value,...difficulty}))}
        onChange={value => run('quiz-difficulty',value ?? undefined)} /></>}
      {v.page === 'quiz-setup' && <Button label={`Quiz with ${agentName}`} variant="primary" clickAction={() => run('start-quiz')} />}
    </>}
    {(v.page === 'quiz-setup' || v.page === 'ai-settings' || v.page === 'detail') && v.ai?.issue && <p role="status">{v.ai.issue}</p>}
    {v.page === 'quiz' && q && <><small>Question {v.questionNumber} of {v.questionCount}</small><h3 className="quiz-question">{q.question}</h3>{v.answer === undefined ? q.choices.map((choice, i) =>
      <Button key={i} label={choice} variant="secondary" clickAction={() => run('answer', String(i))} />) :
      <p className="quiz-selection">{q.choices[v.answer]}<span aria-hidden="true">{v.answer === q.answer ? '✓' : '×'}</span></p>}
      {v.answer !== undefined && <><strong>{q.answer === v.answer ? 'Correct' : 'Correct answer'}</strong>
      {q.answer !== v.answer && <p>{q.choices[q.answer]}</p>}
      <blockquote>{q.evidence}</blockquote><Button label="Read passage" variant="ghost" clickAction={() => run('evidence')} />
      {(v.questionNumber ?? 1)<(v.questionCount ?? 1) && <Button label="Next question" clickAction={() => run('another')} />}
      <div className="quiz-continue"><Button label="Continue reading" variant="primary" clickAction={() => run('continue')} /></div></>}</>}
    {v.page === 'boundary' && <><Button label={v.next ? 'Start next chapter' : 'Finish book'} variant="primary" clickAction={() => run('continue')} />
      <Button label="Chapter recap on TV" clickAction={() => run('recap')} />
      <Button label="Characters on TV" clickAction={() => run('characters')} />
      <Button label="Review chapter" clickAction={() => run('review')} />
      <Button label="Quiz me" clickAction={() => run('quiz')} /></>}
    {v.message && <p role="status">{v.message}</p>}
    {v.page === 'quiz' && !v.busy && !q && <Button label="Try quiz again" clickAction={() => run('retry-quiz')} />}
  </VStack>
}
