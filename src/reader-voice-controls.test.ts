import { expect, it } from 'vitest'
import { chapterNumber, chapterReferences, directReaderCommands, soundsLikeDiscussion } from './reader-voice-controls'

it('identifies spoken chapter references in questions',()=>{
  expect(chapterReferences('Can you give me a summary of chapter 3?')).toEqual([{chapter:'3'}])
  expect(chapterReferences('Recap the third chapter of Dune, please.')).toEqual([{chapter:'3',book:'Dune'}])
  expect(chapterReferences('Could you summarize chapter 3 in this book?')).toEqual([{chapter:'3'}])
  expect(chapterReferences('Tell me about the previous chapter.')).toEqual([{chapter:'previous'}])
  expect(chapterReferences('Compare chapter two and chapter three')).toEqual([{chapter:'2'},{chapter:'3'}])
})

it('uses the chapter and rate from the same request', () => {
  expect(directReaderCommands('Can you go to chapter two and set the speed to three hundred and fifty?')).toEqual([
    {action:'go-to-chapter',value:'2'}, {action:'speed',value:'350'},
  ])
  expect(directReaderCommands('Read at three fifty.')).toEqual([{action:'speed',value:'350'}])
  expect(directReaderCommands('Go to the fourth chapter.')).toEqual([{action:'go-to-chapter',value:'4'}])
  expect(directReaderCommands('Go to chapter 2 and set the speed to 300, and 50')).toEqual([
    {action:'go-to-chapter',value:'2'}, {action:'speed',value:'350'},
  ])
})
it('handles common controls and leaves questions about the book for discussion', () => {
  expect(directReaderCommands('Open my library')).toEqual([{action:'library',value:''}])
  expect(directReaderCommands('Open Cloud Native Java')).toEqual([{action:'open-book',value:'Cloud Native Java'}])
  expect(directReaderCommands('Make the text larger')).toEqual([{action:'text-size',value:'larger'}])
  expect(directReaderCommands('Why did the narrator open the book?')).toEqual([])
  expect(soundsLikeDiscussion('Why did the narrator open the book?')).toBe(true)
})

it('opens the referenced book before a chapter jump and keeps subsequent controls together', () => {
  const expected = [{action:'open-book',value:'Dune'}, {action:'go-to-chapter',value:'2'}]
  expect(directReaderCommands('Go to chapter two of Dune')).toEqual(expected)
  expect(directReaderCommands('Go to chapter two, of Dune.')).toEqual(expected)
  expect(directReaderCommands('Go to chapter two on Dune')).toEqual(expected)
  expect(directReaderCommands('Open Dune at chapter two')).toEqual(expected)
  expect(directReaderCommands('Open Dune, then go to chapter 2')).toEqual(expected)
  expect(directReaderCommands('Chapter 2 of Dune and set the speed to 350')).toEqual([...expected,{action:'speed',value:'350'}])
  expect(directReaderCommands('Open chapter two of Dune at 350 WPM')).toEqual([...expected,{action:'speed',value:'350'}])
  expect(directReaderCommands(',can you bring me to chapter 2 of Dune and set the words per minute to three fifty')).toEqual([
    ...expected,{action:'speed',value:'350'},
  ])
  expect(directReaderCommands('Go to chapter 2 of this book')).toEqual([expected[1]])
  expect(directReaderCommands('Go to chapter two of A Court of Thorns and Roses')).toEqual([
    {action:'open-book',value:'A Court of Thorns and Roses'},expected[1],
  ])
  expect(chapterNumber('Chapter 02')).toBe(2)
  expect(directReaderCommands('Jump to page twelve')).toEqual([{action:'go-to-page',value:'12'}])
  expect(directReaderCommands('Okay, can you now go into authors')).toEqual([{action:'library-view',value:'author'}])
  expect(directReaderCommands('Can you open up the quiz section')).toEqual([{action:'quiz-setup',value:''}])
})

it('uses the menu and selection controls of the glasses directly', () => {
  expect(directReaderCommands('Open reading speed')).toEqual([{action:'headset-menu',value:'reading-speed'}])
  expect(directReaderCommands('Scroll down three')).toEqual([{action:'headset-scroll',value:'3'}])
  expect(directReaderCommands('Choose option B')).toEqual([{action:'headset-select',value:'option B'}])
  expect(directReaderCommands('What’s on the screen')).toEqual([{action:'headset-where',value:''}])
  expect(directReaderCommands('What’s my current reading speed?')).toEqual([{action:'speed',value:'current'}])
  expect(directReaderCommands('Go back')).toEqual([{action:'headset-back',value:''}])
  expect(directReaderCommands('Dictate a note')).toEqual([{action:'headset-menu',value:'take-note'}])
})

it('understands a natural title-first request and a transcribed wake filler',()=>{
  for(const prefix of ["Let's","Lets","Let","Let us"]){
    expect(directReaderCommands(prefix+' open Harry Potter to chapter four')).toEqual([
      {action:'open-book',value:'Harry Potter'},{action:'go-to-chapter',value:'4'},
    ])
  }
})

it('selects the glasses system font or a smaller styled size by voice',()=>{
  expect(directReaderCommands('use the default system font')).toEqual([{action:'text-size',value:'system'}])
  expect(directReaderCommands('set the text size to sixteen')).toEqual([{action:'text-size',value:'16'}])
})
