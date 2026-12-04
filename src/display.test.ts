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
