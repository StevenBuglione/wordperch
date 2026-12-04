import { getTextWidth, pxTruncate } from '@evenrealities/pretext'

const DISPLAY_WIDTH = 576
const SPACE_WIDTH = getTextWidth(' ')

export function centerGlassesText(text: string) {
  const word = pxTruncate(text, DISPLAY_WIDTH - 20)
  const leading = Math.floor((DISPLAY_WIDTH - getTextWidth(word)) / (2 * SPACE_WIDTH))
  return ' '.repeat(Math.max(0, leading)) + word
}
