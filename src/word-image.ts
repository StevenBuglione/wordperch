import { zlibSync } from 'fflate'
import { focusParts } from './focus'

export const WORD_SIZES = [16, 20, 24, 28, 30, 40, 48, 56] as const
export type WordSize = typeof WORD_SIZES[number]
export type ReadingSize = WordSize | 'system'
export const READING_SIZES:readonly ReadingSize[] = ['system',...WORD_SIZES]
export const INK_LABELS = ['Lowest','Dim','Soft','Standard'] as const
export function stepReadingSize(size:ReadingSize,direction:number){
  const index=READING_SIZES.indexOf(size)
  return READING_SIZES[Math.max(0,Math.min(READING_SIZES.length-1,index+direction))]
}
export const DEFAULT_WORD_SIZE = 40

export const STYLED_WPM_LIMIT = 400

export function glassesPlaybackSize(wpm: number, preferred: ReadingSize): WordSize | undefined {
  return preferred === 'system' || wpm > STYLED_WPM_LIMIT ? undefined : preferred
}

export function wordImageBounds(size: WordSize) {
  const width = [128, 144, 160, 176, 176, 216, 256, 288][WORD_SIZES.indexOf(size)]
  const height = Math.ceil((size + 8) / 4) * 4
  return {width, height, x: (576 - width) / 2, y: (288 - height) / 2}
}

const pngSignature = Uint8Array.of(137, 80, 78, 71, 13, 10, 26, 10)
const crc = Uint32Array.from({length: 256}, (_, byte) => {
  for (let i = 0; i < 8; i++) byte = (byte >>> 1) ^ (0xedb88320 & -(byte & 1))
  return byte
})

function pngChunk(type: string, data: Uint8Array) {
  const bytes = new Uint8Array(data.length + 12)
  const view = new DataView(bytes.buffer)
  view.setUint32(0, data.length)
  for (let i = 0; i < 4; i++) bytes[4 + i] = type.charCodeAt(i)
  bytes.set(data, 8)
  let checksum = -1
  for (const byte of bytes.subarray(4, -4)) checksum = (checksum >>> 8) ^ crc[(checksum ^ byte) & 255]
  view.setUint32(bytes.length - 4, ~checksum)
  return bytes
}

export function wordImageRenderer(size: WordSize, ink = 4) {
  const {width, height} = wordImageBounds(size)
  const canvas = document.createElement('canvas')
  canvas.width = width
  canvas.height = height
  const context = canvas.getContext('2d', {alpha: false, willReadFrequently: true})
  if (!context) throw new Error('The word renderer is unavailable')
  const header = new Uint8Array(13)
  const view = new DataView(header.buffer)
  view.setUint32(0, width)
  view.setUint32(4, height)
  header[8] = 4 // Use the 16-level grayscale PNG format accepted by the Even host.
  const headerChunk = pngChunk('IHDR', header)
  const endChunk = pngChunk('IEND', new Uint8Array())
  const stride = width / 2 + 1
  const rows = new Uint8Array(stride * height)
  const cache = new Map<string, Uint8Array>()

  function render(word: string) {
    const saved = cache.get(word)
    if (saved) return saved
    const parts = focusParts(word)
    const font = (pixels: number, index: number) => `${index === 1 ? 700 : 400} ${pixels}px Arial, sans-serif`
    const measure = (pixels: number) => parts.map((part, index) => {
      context!.font = font(pixels, index)
      return context!.measureText(part)
    })
    let pixels: number = size
    let metrics = measure(pixels)
    const advance = () => metrics.reduce((total, part) => total + part.width, 0)
    const inkHeight = Math.max(...metrics.map(part => part.actualBoundingBoxAscent)) +
      Math.max(...metrics.map(part => part.actualBoundingBoxDescent))
    const scale = Math.min(1, (width - 8) / advance(), (height - 4) / inkHeight)
    if (scale < 1) {
      pixels = Math.max(1, Math.floor(pixels * scale))
      metrics = measure(pixels)
    }
    let x = (width - advance()) / 2
    const top = Math.max(...metrics.map(part => part.actualBoundingBoxAscent))
    const bottom = Math.max(...metrics.map(part => part.actualBoundingBoxDescent))
    const baseline = (height + top - bottom) / 2
    context!.fillStyle = '#000'
    context!.fillRect(0, 0, width, height)
    context!.fillStyle = ['#222','#555','#999','#fff'][ink-1] ?? '#fff'
    parts.forEach((part, index) => {
      context!.font = font(pixels, index)
      context!.fillText(part, x, baseline)
      x += metrics[index].width
    })
    const rgba = context!.getImageData(0, 0, width, height).data
    for (let y = 0; y < height; y++) {
      for (let x = 0; x < width; x += 2) {
        const start = (y * width + x) * 4
        rows[y * stride + 1 + x / 2] = (rgba[start] & 240) | (rgba[start + 4] >>> 4)
      }
    }
    const data = pngChunk('IDAT', zlibSync(rows, {level: 3}))
    const png = new Uint8Array(pngSignature.length + headerChunk.length + data.length + endChunk.length)
    let offset = 0
    for (const part of [pngSignature, headerChunk, data, endChunk]) {
      png.set(part, offset)
      offset += part.length
    }
    if (cache.size === 64) cache.delete(cache.keys().next().value!)
    cache.set(word, png)
    return png
  }
  return render
}
