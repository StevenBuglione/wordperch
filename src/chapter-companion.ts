export type ReadingPacket = {
  edition: string
  book: string
  bookId?: string
  chapter: string
  cutoff: number
  complete: boolean
  partial: boolean
  fullChapter?: boolean
  passages: {start: number; end: number; text: string}[]
}

export type ChapterVisual = 'recap' | 'characters'

export type ChapterProgress = Record<string, number>

export function confirmChapterWord(progress: ChapterProgress, start: number, index: number): ChapterProgress {
  const old = progress[start] ?? start - 1
  return index === old + 1 ? {...progress,[start]:index} : progress
}

export function extendReadingRun(run: {first:number; last:number} | undefined, index:number) {
  if (run && index >= run.first && index <= run.last) return run
  return {first:run && index === run.last + 1 ? run.first : index,last:index}
}

export function chapterVisualRequest(text: string): ChapterVisual | undefined {
  if (/\b(?:draw|illustrate|paint)\s+\w|^(?:a\s+)?(?:character illustration|portrait)\b/i.test(text) ||
      (/\b(?:image|illustration|portrait|picture|drawing|artwork)\b/i.test(text) && /\b(?:generate|create|show|make|render)\b/i.test(text))) return undefined
  if (/\b(?:family tree|characters?|cast|relationships?|how .+ related|(?:show|map|explain) .+ family)\b/i.test(text)) return 'characters'
  if (/\b(?:chapter recap|chapter timeline|events in (?:this|that|the) chapter|(?:recap|review|summari[sz]e) (?:this|that|the|chapter|full|whole|entire)|walk me through (?:this|that|the|chapter))\b/i.test(text)) return 'recap'
}

export function chapterPacket(edition: string, book: string, chapter: string, text: string, start: number, cutoff: number,
    complete: boolean, partial = false): ReadingPacket | undefined {
  const first = Math.max(start, cutoff - 94_000)
  const passages: ReadingPacket['passages'] = []
  for (let offset = first; offset < cutoff;) {
    let end = Math.min(offset + 2400, cutoff)
    if (end < cutoff) {
      const line = text.lastIndexOf('\n', end - 1)
      const word = text.lastIndexOf(' ', end - 1)
      if (line > offset + 800) end = line + 1
      else if (word > offset) end = word + 1
      else if (/[\uDC00-\uDFFF]/.test(text[end])) end--
    }
    const body = text.slice(offset, end)
    if (body.trim()) passages.push({start: offset, end, text: body})
    offset = end
  }
  if (!passages.length) return undefined
  return {edition, book, chapter, cutoff, complete, partial: partial || first !== start, passages}
}
