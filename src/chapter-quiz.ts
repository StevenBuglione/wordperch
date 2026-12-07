import {getTextWidth} from '@evenrealities/pretext'
import type {Quiz, QuizSettings} from './notebook'
import {GatewayError, type Gateway} from './kavita'
import {cached} from './storage'

export type QuizItem = {quiz: Quiz; sourceStart: number}
type Context = {anchor:{edition:string}; chapterStart:number; cutoff:number; source:string}

export function quizSources(source:string) {
  const size = 5500
  return [0,1,2].map(index => {
    const start = Math.floor(Math.max(0,source.length-size)*index/2)
    return {start,text:source.slice(start,start+size)}
  })
}

export async function prepareQuiz(ctx:Context, gate:Gateway | null, settings:QuizSettings,
  defaultModel:string|null|undefined, signal:AbortSignal):Promise<QuizItem[]> {
  const model = settings.model ?? defaultModel
  const key = 'quiz-set-v1:' + JSON.stringify([gate?.url,ctx.anchor.edition,ctx.chapterStart,ctx.cutoff,model,settings.difficulty])
  const saved = await cached.read<QuizItem[] | undefined>(key).catch(() => undefined)
  signal.throwIfAborted()
  if (saved?.length) return saved

  const sources = quizSources(ctx.source)
  if (ctx.source.trim().length < 8) throw new Error('Read more of this chapter to start a quiz.')
  const previous:string[] = []
  const questions:Quiz[] = []
  for (const [index,source] of sources.entries()) {
    const position = [ctx.anchor.edition,ctx.chapterStart,ctx.cutoff,index,previous]
    const original = 'quiz-v3:' + JSON.stringify([gate?.url,...position,model,settings.difficulty])
    let question = await cached.read<Quiz | undefined>(original).catch(() => undefined)
    if (!question && !navigator.onLine && !settings.model && settings.difficulty === 'standard')
      question = await cached.read<Quiz | undefined>('quiz-v2:' + JSON.stringify(position)).catch(() => undefined)
    signal.throwIfAborted()
    if (!question || !source.text.includes(question.evidence)) break
    questions.push(question)
    previous.push(question.question)
  }

  if (questions.length < sources.length && gate && navigator.onLine) {
    try {
      const prepared = await gate.chapterQuiz(sources.map(source=>source.text),settings,signal)
      if (!Array.isArray(prepared) || prepared.length !== sources.length)
        throw new Error('Wordperch received an incomplete chapter quiz.')
      questions.splice(0,questions.length,...prepared)
    } catch (error) {
      if (!(error instanceof GatewayError) || error.status !== 404) throw error
      // Older gateways can still prepare an entire quiz before the reader starts.
      for (const source of sources.slice(questions.length)) {
        const question = await gate.quiz(source.text,previous,settings,signal)
        questions.push(question)
        previous.push(question.question)
      }
    }
  }
  signal.throwIfAborted()
  if (!questions.length) throw new Error('Connect your Wordperch gateway to prepare a chapter quiz.')
  if (questions.length > sources.length) throw new Error('Wordperch received an invalid chapter quiz.')
  const items = questions.map((quiz,index) => {
    if (!quiz?.evidence || !sources[index].text.includes(quiz.evidence) || !quiz.question ||
        !Array.isArray(quiz.choices) || quiz.choices.length !== 2 || !quiz.choices.every(choice=>typeof choice==='string' && choice.trim()) ||
        (quiz.answer !== 0 && quiz.answer !== 1)) throw new Error('Wordperch received an invalid quiz question.')
    return {quiz,sourceStart:sources[index].start}
  })
  // A partially cached quiz can still be read offline. Keep it eligible for a full set on reconnect.
  if (items.length === sources.length) void cached.write(key,items).catch(() => {})
  return items
}

export function quizTextPages(value:string) {
  // A G2 text page holds five lines with room for the native text padding.
  const width = 510
  const rows:string[] = []
  const pushLine = (line:string) => {if (line) rows.push(line)}
  for (const paragraph of value.trim().split(/\n+/)) {
    let line = ''
    for (const word of paragraph.trim().split(/\s+/).filter(Boolean)) {
      const candidate = line ? line + ' ' + word : word
      if (getTextWidth(candidate) <= width) {
        line = candidate
        continue
      }
      pushLine(line)
      line = ''
      for (const char of word) {
        if (getTextWidth(line + char) > width) {
          pushLine(line)
          line = ''
        }
        line += char
      }
    }
    pushLine(line)
  }
  const pages:string[] = []
  for (let row=0;row<rows.length;row+=5) pages.push(rows.slice(row,row+5).join('\n'))
  return pages.length ? pages : ['']
}
