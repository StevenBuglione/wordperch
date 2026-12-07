import { unzipSync } from 'fflate'

export type EpubChapter = { id: string; href: string; title: string; text: string; spineIndex: number; heading?: number }
export type ContentsEntry = { title: string; startIndex: number; level: number }
export type SpineStart = { spineIndex: number; startIndex: number }
export type EpubBook = {
  title: string; author: string; authors?: string[]; genres?: string[]; text: string; chapters: EpubChapter[];
  contents: ContentsEntry[]; sections: CatalogChapter[]; spines: SpineStart[]; headings: number[];
  cover?: Blob;
}
export type CatalogChapter = { title: string; startIndex: number; wordCount: number; frontMatter: boolean; spineIndex?: number }
type NavLink = { title: string; href: string; level: number }
type DocumentPart = { title: string; text: string; source: string; heading?: number }

const decoder = new TextDecoder()
const MAX_ARCHIVE_BYTES = 30 * 1024 * 1024
const MAX_EXPANDED_TEXT_BYTES = 64 * 1024 * 1024
const MAX_COVER_BYTES = 5 * 1024 * 1024
const text = (bytes: Uint8Array) => decoder.decode(bytes)
const attr = (s: string, name: string) => s.match(new RegExp(`(?:^|\\s)${name}\\s*=\\s*(?:"([^"]*)"|'([^']*)')`, 'i'))?.slice(1).find(value => value !== undefined) ?? ''
const unescape = (s: string) => s.replace(/&nbsp;/gi, ' ').replace(/&amp;/gi, '&').replace(/&lt;/gi, '<').replace(/&gt;/gi, '>').replace(/&quot;/gi, '"').replace(/&#39;|&apos;/gi, "'").replace(/&#(x[\da-f]+|\d+);/gi, (entity, n: string) => {
  const point = n[0].toLowerCase() === 'x' ? parseInt(n.slice(1), 16) : Number(n)
  return point <= 0x10ffff ? String.fromCodePoint(point) : entity
})
const decode = (path: string) => {
  try { return decodeURIComponent(path) } catch { return path }
}
const directory = (path: string) => path.slice(0, Math.max(0, path.lastIndexOf('/')))
const joinPath = (base: string, href: string) => {
  const parts = `${base}/${href}`.split('/')
  const out: string[] = []
  for (const p of parts) { if (!p || p === '.') continue; if (p === '..') out.pop(); else out.push(p) }
  return out.join('/')
}
const visibleMarkup = (html: string) => html.replace(/<!--[\s\S]*?-->|<(head|script|style|nav)\b[^>]*>[\s\S]*?<\/\1>/gi, ' ')
const htmlText = (html: string, paragraphs = false) => unescape(visibleMarkup(html).replace(/<\/?(?:p|article|section|div|blockquote|h[1-6]|li|br|hr)\b[^>]*>/gi, '\u001e').replace(/<[^>]+>/g, '').replace(/\s+/g, ' ').split('\u001e').map(part => part.trim()).filter(Boolean).join(paragraphs ? '\n' : ' '))

function epub3Links(html: string): NavLink[] {
  const toc = [...html.matchAll(/<nav\b([^>]*)>([\s\S]*?)<\/nav>/gi)]
    .find(match => attr(match[1], 'epub:type').split(/\s+/).includes('toc'))?.[2] ?? ''
  const links: NavLink[] = []
  let depth = 0
  for (const match of toc.matchAll(/<(\/?ol)\b[^>]*>|<a\b([^>]*)>([\s\S]*?)<\/a>/gi)) {
    if (match[1]) depth = Math.max(0, depth + (match[1][0] === '/' ? -1 : 1))
    else links.push({title: htmlText(match[3]), href: attr(match[2], 'href'), level: Math.max(0, depth - 1)})
  }
  return links
}

function epub2Links(xml: string): NavLink[] {
  const links: NavLink[] = []
  const stack: {title: string}[] = []
  const map = xml.match(/<navMap\b[^>]*>([\s\S]*?)<\/navMap>/i)?.[1] ?? ''
  for (const match of map.matchAll(/<(\/?navPoint)\b[^>]*>|<navLabel\b[^>]*>([\s\S]*?)<\/navLabel>|<content\b([^>]*)>/gi)) {
    if (match[1]) {
      if (match[1][0] === '/') stack.pop()
      else stack.push({title: ''})
    } else if (stack.length) {
      const point = stack[stack.length - 1]
      if (match[2]) point.title = htmlText(match[2])
      else links.push({title: point.title, href: attr(match[3], 'src'), level: stack.length - 1})
    }
  }
  return links
}

function navigationTargets(opf: string, manifest: Map<string, {href: string; media: string; properties: string}>, files: Record<string, Uint8Array>, base: string) {
  const nav = [...manifest.values()].find(item => item.properties.split(/\s+/).includes('nav'))
  const ncx = manifest.get(attr(opf.match(/<spine\b[^>]*>/i)?.[0] ?? '', 'toc')) ??
    [...manifest.values()].find(item => item.media === 'application/x-dtbncx+xml')
  const links = nav && files[joinPath(base, nav.href)] ? epub3Links(text(files[joinPath(base, nav.href)])) : []
  const source = links.length ? nav : ncx
  if (!source) return []
  const navPath = joinPath(base, source.href)
  const entries = links.length ? links : files[navPath] ? epub2Links(text(files[navPath])) : []
  return entries.filter(entry => entry.title && entry.href && !/^(?:[\w+.-]+:|\/\/)/.test(entry.href)).map(entry => {
    const [file, fragment = ''] = unescape(entry.href).split('#', 2)
    const path = file ? joinPath(directory(navPath), decode(file.split('?')[0])) : navPath
    return {...entry, path, fragment: decode(fragment)}
  })
}

export function parseEpub(buffer: ArrayBuffer): EpubBook {
  if (buffer.byteLength > MAX_ARCHIVE_BYTES) throw new Error('EPUB must be smaller than 30 MB')
  let expandedTextBytes = 0
  const files = unzipSync(new Uint8Array(buffer), {
    filter: file => {
      const isTextResource = file.name === 'META-INF/container.xml' || /\.(?:opf|xml|xhtml|html?|ncx)$/i.test(file.name)
      if (!isTextResource) return false
      expandedTextBytes += file.originalSize
      if (expandedTextBytes > MAX_EXPANDED_TEXT_BYTES) throw new Error('EPUB text is too large to import safely')
      return true
    },
  })
  const container = text(files['META-INF/container.xml'] ?? new Uint8Array())
  const opfPath = attr(container.match(/<rootfile\b[^>]*>/i)?.[0] ?? '', 'full-path')
  if (!opfPath || !files[opfPath]) throw new Error('EPUB package document not found')
  const opf = text(files[opfPath]); const base = directory(opfPath)
  const metadata = opf.match(/<metadata\b[\s\S]*?<\/metadata>/i)?.[0] ?? ''
  const title = htmlText(metadata.match(/<dc:title\b[^>]*>([\s\S]*?)<\/dc:title>/i)?.[1] ?? '')
  const authors = [...metadata.matchAll(/<dc:creator\b[^>]*>([\s\S]*?)<\/dc:creator>/gi)].map(m => htmlText(m[1])).filter(Boolean)
  const genres = [...metadata.matchAll(/<dc:subject\b[^>]*>([\s\S]*?)<\/dc:subject>/gi)].map(m => htmlText(m[1])).filter(Boolean)
  const author = authors[0] ?? ''
  const manifest = new Map<string, { href: string; media: string; properties: string }>()
  for (const m of opf.matchAll(/<item\b([^>]+)>/gi)) {
    const href = decode(unescape(attr(m[1], 'href')).split(/[?#]/, 1)[0])
    manifest.set(attr(m[1], 'id'), {
      href,
      media: attr(m[1], 'media-type'),
      properties: attr(m[1], 'properties'),
    })
  }
  const coverId = [...metadata.matchAll(/<meta\b([^>]+)>/gi)]
    .map(match => match[1]).find(tag => attr(tag, 'name').toLowerCase() === 'cover')
  const coverItem = [...manifest.values()].find(item => item.properties.split(/\s+/).includes('cover-image')) ??
    (coverId ? manifest.get(attr(coverId, 'content')) : undefined)
  let cover: Blob | undefined
  if (coverItem && /^image\/(?:jpeg|png|gif|webp|avif)$/i.test(coverItem.media)) {
    const path = joinPath(base, coverItem.href)
    try {
      const image = unzipSync(new Uint8Array(buffer), {filter: file => file.name === path && file.originalSize <= MAX_COVER_BYTES})[path]
      if (image?.length) cover = new Blob([new Uint8Array(image)], {type: coverItem.media.toLowerCase()})
    } catch { /* A damaged cover should not make a readable EPUB fail to import. */ }
  }
  const spine = [...opf.matchAll(/<itemref\b([^>]+)>/gi)].map(m => attr(m[1], 'idref'))
  const targets = navigationTargets(opf, manifest, files, base)
  const wanted = new Map<string, Set<string>>()
  for (const {path, fragment} of targets) {
    if (!wanted.has(path)) wanted.set(path, new Set())
    wanted.get(path)!.add(fragment)
  }
  const locations = new Map<string, Map<string, number>>()
  const chapters: EpubChapter[] = []
  const spines: SpineStart[] = []
  const headings: number[] = []
  let startIndex = 0
  for (const [spineOffset, id] of spine.entries()) {
    const item = manifest.get(id)
    if (!item || item.properties.split(/\s+/).includes('nav') || !/^application\/(xhtml|xml)|text\/html/i.test(item.media)) continue
    const href = joinPath(base, item.href)
    const html = text(files[href] ?? new Uint8Array())
    if (!html) continue
    const fallback = `Chapter ${chapters.length + 1}`
    const parts = documentParts(html, fallback)
    if (!parts.some(part => part.text)) continue
    spines.push({spineIndex: spineOffset + 1, startIndex})
    const fragments = wanted.get(href)
    const anchors = new Map<string, number>([['', startIndex]])
    if (!locations.has(href)) locations.set(href, anchors)
    for (const part of parts) {
      if (fragments) {
        const source = visibleMarkup(part.source)
        for (const match of source.matchAll(/<[a-z][^>]*>/gi)) {
          const fragment = unescape(attr(match[0], 'id') || attr(match[0], 'name'))
          if (fragments.has(fragment) && !anchors.has(fragment)) {
            anchors.set(fragment, startIndex + wordCount(htmlText(source.slice(0, match.index))))
          }
        }
      }
      if (!part.text) continue
      if (part.heading) headings.push(startIndex)
      chapters.push({ id: `${id}:${chapters.length}`, href, spineIndex: spineOffset + 1, title: part.title, text: part.text, heading: part.heading })
      startIndex += wordCount(part.text)
    }
  }
  const fallback = catalogChapters(chapters)
  const toc = targets.flatMap(({title, path, fragment, level}) => {
    const index = locations.get(path)?.get(fragment)
    return index !== undefined && index < startIndex ? [{title, startIndex: index, level}] : []
  })
  const topLevel = chapters.reduce((level, chapter) => Math.min(level, chapter.heading ?? level), 3)
  const contents = toc.length ? toc : fallback.map(({title, startIndex}, index) => ({
    title, startIndex, level: chapters[index].heading ? chapters[index].heading! - topLevel : 0,
  }))
  const sections = toc.length ? readingSections(toc, fallback, startIndex) : fallback
  return { title, author, authors, genres, cover, chapters, contents, sections, spines, headings, text: chapters.map(c => c.text).join('\n\n') }
}

function readingSections(toc: ContentsEntry[], fallback: CatalogChapter[], total: number): CatalogChapter[] {
  const starts = new Map<number, ContentsEntry>()
  for (const entry of toc) {
    if (!starts.has(entry.startIndex) || entry.level > starts.get(entry.startIndex)!.level) starts.set(entry.startIndex, entry)
  }
  if (!starts.has(0) && fallback.length) starts.set(0, {...fallback[0], level: 0})
  const ordered = [...starts.values()].sort((a, b) => a.startIndex - b.startIndex)
  return ordered.map((entry, index) => ({
    title: entry.title, startIndex: entry.startIndex, wordCount: (ordered[index + 1]?.startIndex ?? total) - entry.startIndex,
    frontMatter: isFrontMatterText(entry.title, '') || (index === 0 && entry.startIndex !== toc[0].startIndex && Boolean(fallback[0]?.frontMatter)),
  }))
}

export function splitDocument(html: string, fallbackTitle: string): { title: string; text: string }[] {
  return documentParts(html, fallbackTitle).filter(part => part.text).map(({title, text}) => ({title, text}))
}

function documentParts(html: string, fallbackTitle: string): DocumentPart[] {
  const marker = html.match(/\*{3}[^*]*START OF (?:THE|THIS) PROJECT GUTENBERG EBOOK[^*]*\*{3}/i)
  if (!marker || marker.index == null) return splitHtmlParts(html, fallbackTitle)
  const source = html.slice(0, marker.index + marker[0].length)
  const front = htmlText(source)
  const rest = splitHtmlParts(html.slice(marker.index + marker[0].length), fallbackTitle)
  return [
    ...(front ? [{ title: 'Front matter', text: front, source }] : []),
    ...rest,
  ]
}

export function splitHtmlChapters(html: string, fallbackTitle: string): { title: string; text: string }[] {
  return splitHtmlParts(html, fallbackTitle).filter(part => part.text).map(({title, text}) => ({title, text}))
}

function splitHtmlParts(html: string, fallbackTitle: string): DocumentPart[] {
  const headingRe = /<h([1-3])\b[^>]*>[\s\S]*?<\/h\1>/gi
  const matches = [...html.matchAll(headingRe)]
  if (!matches.length) {
    const body = htmlText(html, true)
    return body ? [{ title: fallbackTitle, text: body, source: html }] : []
  }
  const parts: DocumentPart[] = []
  const lead = html.slice(0, matches[0].index)
  const preamble = htmlText(lead, true)
  if (lead) parts.push({ title: isFrontMatterText(fallbackTitle, preamble) ? 'Front matter' : fallbackTitle, text: preamble, source: lead })
  for (let i = 0; i < matches.length; i += 1) {
    const start = matches[i].index ?? 0
    const end = i + 1 < matches.length ? matches[i + 1].index ?? html.length : html.length
    const title = htmlText(matches[i][0]) || fallbackTitle
    const source = html.slice(start, end)
    const text = htmlText(source, true)
    if (text) parts.push({ title, text, source, heading: Number(matches[i][1]) })
  }
  return parts
}

export function isFrontMatter(chapter: { title: string; text: string; href?: string }): boolean {
  return isFrontMatterText(chapter.title, chapter.text, chapter.href)
}

export function catalogChapters(chapters: (Pick<EpubChapter, 'title' | 'text' | 'href'> & { spineIndex?: number })[]): CatalogChapter[] {
  const catalog: CatalogChapter[] = []
  let startIndex = 0
  for (const chapter of chapters) {
    const count = wordCount(chapter.text)
    if (!count) continue
    catalog.push({
      title: chapter.title,
      startIndex,
      wordCount: count,
      frontMatter: isFrontMatter(chapter),
      spineIndex: chapter.spineIndex,
    })
    startIndex += count
  }
  return catalog
}

export function firstReadableChapter(chapters: CatalogChapter[]): CatalogChapter | undefined {
  return chapters.find(chapter => !chapter.frontMatter) ?? chapters[0]
}

export function chapterAt<T extends {startIndex: number}>(chapters: T[], index: number): T | undefined {
  let current: T | undefined
  for (const chapter of chapters) {
    if (chapter.startIndex > index) break
    current = chapter
  }
  return current
}

function isFrontMatterText(title: string, text: string, href = ''): boolean {
  const hay = `${title}\n${text.slice(0, 1200)}\n${href}`
  if (/project\s+gutenberg/i.test(hay)) return true
  if (/gutenberg[- ]tm/i.test(hay)) return true
  if (/www\.gutenberg\.org/i.test(hay)) return true
  if (/\bebook\s+is\s+for\s+the\s+use\s+of\s+anyone\s+anywhere/i.test(hay)) return true
  if (/start of (the|this) project gutenberg/i.test(hay)) return true
  if (/end of (the|this) project gutenberg/i.test(hay)) return true
  if (/^(cover|title page|imprint|copyright|license|colophon|contents|table of contents|front matter)$/i.test(title.trim())) return true
  if (/^(?:praise for\b|other books by\b|also by\b|dedication$)/i.test(title.trim())) return true
  if (/(cover|titlepage|title-page|imprint|\btoc\b|copyright|license|about)(page)?/i.test(href)) return true
  return false
}

function wordCount(value: string) {
  return value.trim() ? value.trim().split(/\s+/).length : 0
}
