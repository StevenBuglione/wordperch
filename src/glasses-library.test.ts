import { expect, it } from 'vitest'
import { glassesLibrary } from './glasses-library'
import { browseWords } from './browse-words'
import { readingWords } from './words'
import { getTextWidth } from '@evenrealities/pretext'
import { bookFromInput } from './library'
import { shelfItems } from './shelf'

const local = bookFromInput('local',{title:'Été',author:'S. Tides',originalFilename:'ete.epub',text:'the pier',genres:['Travel']})
const items = shelfItems([
  {id:'a', title:'Été', author:'S. Tides', authors:['S. Tides','River Lee'], genres:['travel','History'], cover:true},
  {id:'b', title:'200 Leagues',author:'',cover:false},
], [local])

it('indexes each distinct edition once per real group, including secondary authors and cached EPUB subjects', () => {
  expect(glassesLibrary(items,{kind:'home'}).rows.map(r=>r.label)).toEqual(['Continue reading','Browse books','Downloads'])
  expect(glassesLibrary(items,{kind:'title'}).rows.map(r=>r.label)).toEqual(['#','E'])
  expect(glassesLibrary(items,{kind:'genre'}).rows.map(r=>r.label)).toEqual(['History','travel','Uncategorized'])
  expect(glassesLibrary(items,{kind:'genre',group:'Travel'}).rows[0].book?.book?.id).toBe('local')
  expect(glassesLibrary(items,{kind:'author',group:'River Lee'}).rows[0].label).toBe('Été')
  expect(glassesLibrary(items,{kind:'genre',group:'Uncategorized'}).rows.map(r=>r.label)).toEqual(['200 Leagues'])
  expect(glassesLibrary(items,{kind:'downloaded'}).rows.map(r=>r.label)).toEqual(['Été'])
  expect(glassesLibrary(items,{kind:'recent'}).rows.map(r=>r.label)).toEqual([])
})

it('keeps selection outside the prose, preserves punctuation and fits nearby words on the display', () => {
  const text="Old paragraph.\nDon't worry—well said. " + 'indivisibilities '.repeat(16) + '\nNew paragraph.'
  const {tokens} = readingWords(text)
  const index = tokens.findIndex(token=>token.text === 'well')
  const selected = browseWords(text,tokens,index)
  expect(selected.word).toBe('well')
  expect(selected.passage.before).toBe("Don't worry—")
  expect(selected.passage.after).toMatch(/^said\. indivisibilities/)
  for (const line of selected.passage.after.split('\n')) expect(getTextWidth(line)).toBeLessThanOrEqual(516)
  expect(browseWords(text,tokens,0).passage.before).toBe('')
  expect(browseWords(text,tokens,tokens.length-1).passage.after).toBe('')
  const literal='Use <well> here'
  expect(browseWords(literal,readingWords(literal).tokens,1).word).toBe('<well>')
})
