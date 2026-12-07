import { getTextWidth } from '@evenrealities/pretext'
import { describe, expect, it } from 'vitest'
import { centerGlassesText } from './display'
import { glassesPlaybackSize } from './word-image'

describe('glasses word display', () => {
  it.each(['I', 'Typography', 'émerveillé'])('centers the single word %s', word => {
    const padded = centerGlassesText(word)
    const center = getTextWidth(padded) - getTextWidth(word) / 2
    expect(padded.trim()).toBe(word)
    expect(Math.abs(center - 288)).toBeLessThanOrEqual(getTextWidth(' '))
  })
  it('uses the preferred size through 400 WPM and native text above it', () => {
    expect([399, 400, 401, 505, 400].map(speed => glassesPlaybackSize(speed, 56)))
      .toEqual([56, 56, undefined, undefined, 56])
  })
  it('keeps an oversized word within the display', () => {
    expect(getTextWidth(centerGlassesText('ExtremelyLongWord'.repeat(16)))).toBeLessThanOrEqual(576)
  })
})

it('previews all smaller sizes and preserves a system-font choice across the fast-mode threshold',async()=>{
  const {stepReadingSize,wordImageBounds,WORD_SIZES}=await import('./word-image')
  expect(WORD_SIZES.filter(s=>s<30)).toEqual([16,20,24,28])
  for(const size of WORD_SIZES){
    const bounds=wordImageBounds(size)
    expect(bounds.x+bounds.width/2).toBe(288)
    expect(bounds.y+bounds.height/2).toBe(144)
  }
  expect(stepReadingSize(16,-1)).toBe('system')
  expect(stepReadingSize('system',1)).toBe(16)
  expect(glassesPlaybackSize(200,'system')).toBeUndefined()
  expect(glassesPlaybackSize(401,16)).toBeUndefined()
  expect(glassesPlaybackSize(400,16)).toBe(16)
})
