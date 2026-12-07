import {describe, expect, it} from 'vitest'
import {chapterPacket, chapterVisualRequest, confirmChapterWord, extendReadingRun} from './chapter-companion'

describe('chapter companion', () => {
  it('limits evidence to the confirmed text range', () => {
    const scene = '🌙 Mara found the chart. '
    const text = scene + 'Her alias was revealed in the next chapter.'
    const packet = chapterPacket('edition','Book','Chapter 2',text,0,scene.length,true)
    expect(packet?.passages.map(p => p.text).join('')).toBe(scene)
    expect(packet?.passages.at(-1)?.end).toBe(scene.length)
  })

  it('does not count a seek as confirmed chapter reading', () => {
    const progress = confirmChapterWord({},20,20)
    expect(confirmChapterWord(progress,20,40)).toBe(progress)
    expect(confirmChapterWord(progress,20,21)).toEqual({20:21})
    const run = extendReadingRun({first:20,last:21},40)
    expect(extendReadingRun(run,41)).toEqual({first:40,last:41})
  })

  it('recognizes recap and character commands', () => {
    expect(chapterVisualRequest('Walk me through that chapter')).toBe('recap')
    expect(chapterVisualRequest('Show me her family tree')).toBe('characters')
    expect(chapterVisualRequest('Generate a character illustration of Paul Atreides')).toBeUndefined()
    expect(chapterVisualRequest('Illustrate this character')).toBeUndefined()
    expect(chapterVisualRequest('Draw the harbor')).toBeUndefined()
  })
})
