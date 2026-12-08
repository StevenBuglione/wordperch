/**
 * Minimal, zero-dependency ISO/IEC 18004 QR Code encoder (Byte mode, ECC Level M, Versions 1–10).
 * Generates a self-contained SVG data URI locally so pairing URLs never leave the private network.
 */

interface VersionSpec {
  version: number
  ecPerBlock: number
  blocks: Array<{ count: number; dataCw: number }>
  alignment: number[]
}

const VERSIONS: VersionSpec[] = [
  {version: 1, ecPerBlock: 10, blocks: [{count: 1, dataCw: 16}], alignment: []},
  {version: 2, ecPerBlock: 16, blocks: [{count: 1, dataCw: 28}], alignment: [6, 18]},
  {version: 3, ecPerBlock: 26, blocks: [{count: 1, dataCw: 44}], alignment: [6, 22]},
  {version: 4, ecPerBlock: 18, blocks: [{count: 2, dataCw: 32}], alignment: [6, 26]},
  {version: 5, ecPerBlock: 24, blocks: [{count: 2, dataCw: 43}], alignment: [6, 30]},
  {version: 6, ecPerBlock: 16, blocks: [{count: 4, dataCw: 27}], alignment: [6, 34]},
  {version: 7, ecPerBlock: 18, blocks: [{count: 4, dataCw: 31}], alignment: [6, 22, 38]},
  {version: 8, ecPerBlock: 22, blocks: [{count: 2, dataCw: 38}, {count: 2, dataCw: 39}], alignment: [6, 24, 42]},
  {version: 9, ecPerBlock: 22, blocks: [{count: 3, dataCw: 36}, {count: 2, dataCw: 37}], alignment: [6, 26, 46]},
  {version: 10, ecPerBlock: 26, blocks: [{count: 4, dataCw: 43}, {count: 1, dataCw: 44}], alignment: [6, 28, 50]},
]

const GF_EXP = new Uint8Array(512)
const GF_LOG = new Uint8Array(256)
{
  let value = 1
  for (let i = 0; i < 255; i++) {
    GF_EXP[i] = value
    GF_LOG[value] = i
    value = value << 1
    if (value & 0x100) value ^= 0x11d
  }
  for (let i = 255; i < 512; i++) GF_EXP[i] = GF_EXP[i - 255]
}

function gfMul(a: number, b: number): number {
  return a === 0 || b === 0 ? 0 : GF_EXP[GF_LOG[a] + GF_LOG[b]]
}

function rsGenerator(degree: number): Uint8Array {
  let poly = new Uint8Array([1])
  for (let i = 0; i < degree; i++) {
    const next = new Uint8Array(poly.length + 1)
    const factor = GF_EXP[i]
    for (let j = 0; j < poly.length; j++) {
      next[j] ^= poly[j]
      next[j + 1] ^= gfMul(poly[j], factor)
    }
    poly = next
  }
  return poly
}

function rsRemainder(data: Uint8Array, ecCount: number): Uint8Array {
  const gen = rsGenerator(ecCount)
  const remainder = new Uint8Array(ecCount)
  for (const byte of data) {
    const factor = byte ^ remainder[0]
    remainder.copyWithin(0, 1)
    remainder[ecCount - 1] = 0
    if (factor !== 0) {
      for (let i = 0; i < ecCount; i++) remainder[i] ^= gfMul(gen[i + 1], factor)
    }
  }
  return remainder
}

function bchRemainder(value: number, bits: number, generator: number): number {
  let rem = value << bits
  const topBit = 1 << bits
  for (let shift = 16; shift >= 0; shift--) {
    if (rem & (topBit << shift)) rem ^= generator << shift
  }
  return rem
}

function formatBits(mask: number): number {
  // ECC Level M = 0b00
  const data = mask & 0x7
  return ((data << 10) | bchRemainder(data, 10, 0x537)) ^ 0x5412
}

function versionBits(version: number): number {
  return (version << 12) | bchRemainder(version, 12, 0x1f25)
}

function totalDataCodewords(spec: VersionSpec): number {
  return spec.blocks.reduce((sum, group) => sum + group.count * group.dataCw, 0)
}

function selectSpec(byteLength: number): VersionSpec {
  for (const spec of VERSIONS) {
    const countBits = spec.version <= 9 ? 8 : 16
    const capacityBits = totalDataCodewords(spec) * 8
    if (4 + countBits + byteLength * 8 <= capacityBits) return spec
  }
  throw new Error(`QR payload too long (${byteLength} bytes; max 213 bytes).`)
}

function encodeCodewords(bytes: Uint8Array, spec: VersionSpec): Uint8Array {
  const dataCwTotal = totalDataCodewords(spec)
  const bits: number[] = []
  const pushBits = (value: number, width: number) => {
    for (let i = width - 1; i >= 0; i--) bits.push((value >>> i) & 1)
  }
  // Byte mode indicator (0100)
  pushBits(0b0100, 4)
  pushBits(bytes.length, spec.version <= 9 ? 8 : 16)
  for (const byte of bytes) pushBits(byte, 8)
  const totalBits = dataCwTotal * 8
  // Terminator (up to 4 zero bits)
  for (let i = 0; i < 4 && bits.length < totalBits; i++) bits.push(0)
  // Pad to byte boundary
  while (bits.length % 8 !== 0) bits.push(0)

  const data = new Uint8Array(dataCwTotal)
  let out = 0
  for (let i = 0; i < bits.length; i += 8) {
    let byte = 0
    for (let b = 0; b < 8; b++) byte = (byte << 1) | bits[i + b]
    data[out++] = byte
  }
  const padBytes = [0xec, 0x11]
  let padIndex = 0
  while (out < dataCwTotal) data[out++] = padBytes[padIndex++ & 1]

  const dataBlocks: Uint8Array[] = []
  const ecBlocks: Uint8Array[] = []
  let offset = 0
  for (const group of spec.blocks) {
    for (let i = 0; i < group.count; i++) {
      const slice = data.subarray(offset, offset + group.dataCw)
      offset += group.dataCw
      dataBlocks.push(slice)
      ecBlocks.push(rsRemainder(slice, spec.ecPerBlock))
    }
  }

  const maxDataLen = Math.max(...dataBlocks.map(block => block.length))
  const interleaved = new Uint8Array(dataCwTotal + ecBlocks.length * spec.ecPerBlock)
  let pos = 0
  for (let i = 0; i < maxDataLen; i++) {
    for (const block of dataBlocks) {
      if (i < block.length) interleaved[pos++] = block[i]
    }
  }
  for (let i = 0; i < spec.ecPerBlock; i++) {
    for (const block of ecBlocks) interleaved[pos++] = block[i]
  }
  return interleaved
}

function maskMatches(mask: number, row: number, col: number): boolean {
  switch (mask) {
    case 0: return (row + col) % 2 === 0
    case 1: return row % 2 === 0
    case 2: return col % 3 === 0
    case 3: return (row + col) % 3 === 0
    case 4: return (Math.floor(row / 2) + Math.floor(col / 3)) % 2 === 0
    case 5: return ((row * col) % 2 + (row * col) % 3) === 0
    case 6: return (((row * col) % 2 + (row * col) % 3) % 2) === 0
    default: return (((row + col) % 2 + (row * col) % 3) % 2) === 0
  }
}

function penaltyScore(modules: boolean[], size: number): number {
  let score = 0
  const at = (r: number, c: number) => modules[r * size + c]

  // Rule 1: 5+ consecutive same-color modules in row or column
  for (let r = 0; r < size; r++) {
    let runColor = at(r, 0)
    let runLen = 1
    for (let c = 1; c < size; c++) {
      const color = at(r, c)
      if (color === runColor) runLen++
      else {
        if (runLen >= 5) score += 3 + (runLen - 5)
        runColor = color
        runLen = 1
      }
    }
    if (runLen >= 5) score += 3 + (runLen - 5)
  }
  for (let c = 0; c < size; c++) {
    let runColor = at(0, c)
    let runLen = 1
    for (let r = 1; r < size; r++) {
      const color = at(r, c)
      if (color === runColor) runLen++
      else {
        if (runLen >= 5) score += 3 + (runLen - 5)
        runColor = color
        runLen = 1
      }
    }
    if (runLen >= 5) score += 3 + (runLen - 5)
  }

  // Rule 2: 2x2 blocks of same color
  for (let r = 0; r < size - 1; r++) {
    for (let c = 0; c < size - 1; c++) {
      const color = at(r, c)
      if (color === at(r, c + 1) && color === at(r + 1, c) && color === at(r + 1, c + 1)) score += 3
    }
  }

  // Rule 3: Finder-like 1:1:3:1:1 patterns with 4 light modules on either side
  const patternA = [true, false, true, true, true, false, true, false, false, false, false]
  const patternB = [false, false, false, false, true, false, true, true, true, false, true]
  for (let r = 0; r < size; r++) {
    for (let c = 0; c <= size - 11; c++) {
      let matchA = true
      let matchB = true
      for (let i = 0; i < 11; i++) {
        const value = at(r, c + i)
        if (value !== patternA[i]) matchA = false
        if (value !== patternB[i]) matchB = false
      }
      if (matchA || matchB) score += 40
    }
  }
  for (let c = 0; c < size; c++) {
    for (let r = 0; r <= size - 11; r++) {
      let matchA = true
      let matchB = true
      for (let i = 0; i < 11; i++) {
        const value = at(r + i, c)
        if (value !== patternA[i]) matchA = false
        if (value !== patternB[i]) matchB = false
      }
      if (matchA || matchB) score += 40
    }
  }

  // Rule 4: Dark/light balance
  let dark = 0
  for (const value of modules) if (value) dark++
  const percent = (dark * 100) / (size * size)
  const k = Math.floor(Math.abs(percent - 50) / 5)
  score += k * 10
  return score
}

export interface QrMatrix {
  version: number
  size: number
  modules: boolean[]
}

export function encodeQrMatrix(text: string): QrMatrix {
  const bytes = new TextEncoder().encode(text)
  const spec = selectSpec(bytes.length)
  const size = 17 + 4 * spec.version
  const codewords = encodeCodewords(bytes, spec)

  const base = new Array<boolean>(size * size).fill(false)
  const isFunc = new Array<boolean>(size * size).fill(false)

  const setFunc = (row: number, col: number, dark: boolean) => {
    if (row < 0 || row >= size || col < 0 || col >= size) return
    base[row * size + col] = dark
    isFunc[row * size + col] = true
  }

  // Finder patterns + separators
  const drawFinder = (top: number, left: number) => {
    for (let dr = -1; dr <= 7; dr++) {
      for (let dc = -1; dc <= 7; dc++) {
        const dist = Math.max(Math.abs(dr - 3), Math.abs(dc - 3))
        setFunc(top + dr, left + dc, dist !== 2 && dist !== 4)
      }
    }
  }
  drawFinder(0, 0)
  drawFinder(0, size - 7)
  drawFinder(size - 7, 0)

  // Timing patterns
  for (let i = 8; i < size - 8; i++) {
    setFunc(6, i, i % 2 === 0)
    setFunc(i, 6, i % 2 === 0)
  }

  // Alignment patterns
  const centers = spec.alignment
  for (let i = 0; i < centers.length; i++) {
    for (let j = 0; j < centers.length; j++) {
      if ((i === 0 && j === 0) || (i === 0 && j === centers.length - 1) || (i === centers.length - 1 && j === 0)) continue
      const cr = centers[i]
      const cc = centers[j]
      for (let dr = -2; dr <= 2; dr++) {
        for (let dc = -2; dc <= 2; dc++) {
          const dist = Math.max(Math.abs(dr), Math.abs(dc))
          setFunc(cr + dr, cc + dc, dist !== 1)
        }
      }
    }
  }

  // Reserve format info + dark module
  const writeFormat = (grid: boolean[], mask: number) => {
    const bits = formatBits(mask)
    const set = (r: number, c: number, bitIndex: number) => {
      grid[r * size + c] = ((bits >>> bitIndex) & 1) === 1
    }
    for (let i = 0; i <= 5; i++) set(8, i, 14 - i)
    set(8, 7, 8)
    set(8, 8, 7)
    set(7, 8, 6)
    for (let i = 0; i <= 5; i++) set(5 - i, 8, 5 - i)
    for (let i = 0; i <= 6; i++) set(size - 1 - i, 8, 14 - i)
    grid[(size - 8) * size + 8] = true
    for (let i = 0; i <= 7; i++) set(8, size - 8 + i, 7 - i)
  }
  for (let i = 0; i <= 8; i++) {
    if (i !== 6) {
      isFunc[8 * size + i] = true
      isFunc[i * size + 8] = true
    }
  }
  for (let i = size - 8; i < size; i++) {
    isFunc[8 * size + i] = true
    isFunc[i * size + 8] = true
  }

  // Version information for V7–V10
  if (spec.version >= 7) {
    const bits = versionBits(spec.version)
    for (let i = 0; i < 18; i++) {
      const dark = ((bits >>> i) & 1) === 1
      const a = Math.floor(i / 3)
      const b = size - 11 + (i % 3)
      setFunc(b, a, dark)
      setFunc(a, b, dark)
    }
  }

  // Place data bits in two-column zig-zag
  let bitIndex = 0
  const totalBits = codewords.length * 8
  let upward = true
  for (let col = size - 1; col >= 1; col -= 2) {
    if (col === 6) col = 5
    for (let step = 0; step < size; step++) {
      const row = upward ? size - 1 - step : step
      for (let dx = 0; dx < 2; dx++) {
        const c = col - dx
        const idx = row * size + c
        if (isFunc[idx]) continue
        let dark = false
        if (bitIndex < totalBits) {
          dark = ((codewords[bitIndex >>> 3] >>> (7 - (bitIndex & 7))) & 1) === 1
          bitIndex++
        }
        base[idx] = dark
      }
    }
    upward = !upward
  }

  // Evaluate all 8 masks and choose the lowest penalty score
  let bestModules = base
  let bestScore = Number.POSITIVE_INFINITY
  for (let mask = 0; mask < 8; mask++) {
    const candidate = base.slice()
    for (let row = 0; row < size; row++) {
      for (let col = 0; col < size; col++) {
        const idx = row * size + col
        if (!isFunc[idx] && maskMatches(mask, row, col)) candidate[idx] = !candidate[idx]
      }
    }
    writeFormat(candidate, mask)
    const score = penaltyScore(candidate, size)
    if (score < bestScore) {
      bestScore = score
      bestModules = candidate
    }
  }

  return {version: spec.version, size, modules: bestModules}
}

export function renderQrSvg(text: string): string {
  const {size, modules} = encodeQrMatrix(text)
  const quiet = 4
  const total = size + quiet * 2
  const parts: string[] = []
  for (let row = 0; row < size; row++) {
    let col = 0
    while (col < size) {
      if (!modules[row * size + col]) {
        col++
        continue
      }
      const start = col
      while (col < size && modules[row * size + col]) col++
      const width = col - start
      parts.push(`M${start + quiet} ${row + quiet}h${width}v1h-${width}z`)
    }
  }
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${total} ${total}" shape-rendering="crispEdges"><rect width="${total}" height="${total}" rx="2.5" fill="#f7f6f3"/><path d="${parts.join('')}" fill="#0b0c0e"/></svg>`
}

export function qrSvgDataUri(text: string): string {
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(renderQrSvg(text))}`
}
