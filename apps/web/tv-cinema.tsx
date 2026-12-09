import { useCallback, useEffect, useMemo, useRef, useState, type FormEvent } from 'react'
import { AspectRatio } from '@astryxdesign/core/AspectRatio'
import { Button } from '@astryxdesign/core/Button'
import { Carousel } from '@astryxdesign/core/Carousel'
import { ClickableCard } from '@astryxdesign/core/ClickableCard'
import { Divider } from '@astryxdesign/core/Divider'
import { Grid } from '@astryxdesign/core/Grid'
import { Card, HStack, Layout, LayoutContent, LayoutHeader, VStack } from '@astryxdesign/core/Layout'
import { List, ListItem } from '@astryxdesign/core/List'
import { Overlay } from '@astryxdesign/core/Overlay'
import { ProgressBar } from '@astryxdesign/core/ProgressBar'
import { SegmentedControl, SegmentedControlItem } from '@astryxdesign/core/SegmentedControl'
import { Spinner } from '@astryxdesign/core/Spinner'
import { StatusDot } from '@astryxdesign/core/StatusDot'
import { Heading, Text } from '@astryxdesign/core/Text'
import { TextInput } from '@astryxdesign/core/TextInput'
import { TopNav } from '@astryxdesign/core/TopNav'
import { focusParts } from '../../src/focus'
import { DEFAULT_WPM } from '../../src/reader'
import { readingWords } from '../../src/words'

interface CinemaBook {
  id: string
  title: string
  library: string
  author?: string | null
  editionId?: string | null
  sectionHref?: string | null
  progressPercent: number
  coverPath: string
}

interface CinemaNote {
  id: string
  title: string
  bookTitle: string
  chapter: string
  body: string
  createdAt: number
}

interface CinemaBoard {
  id: string
  title: string
  kind: string
  bookTitle: string
  subtitle: string
  createdAt: number
}

interface CinemaEnrichment {
  fieldKey: string
  title: string
  category: string
  valueText: string
  quote: string
  quoteHref: string
}

interface CinemaHome {
  deviceName: string
  readerName: string
  canRead: boolean
  featured?: CinemaBook | null
  books: CinemaBook[]
  notes: CinemaNote[]
  boards: CinemaBoard[]
}

interface SectionInfo {
  href: string
  index: number
  length: number
}

interface BookDetailPayload {
  book: CinemaBook
  canRead: boolean
  sections: SectionInfo[]
  enrichments: CinemaEnrichment[]
  notes: CinemaNote[]
  boards: CinemaBoard[]
}

interface OpenTvBook {
  editionId: string
  title: string
  author?: string | null
  href: string
  offset: number
  sections: SectionInfo[]
  text: string
  sha256: string
}

type TvTab = 'Home' | 'Library' | 'Notebook' | 'Boards'

function fallbackArtUri(title: string): string {
  let hash = 0
  for (let i = 0; i < title.length; i++) hash = ((hash << 5) - hash + title.charCodeAt(i)) | 0
  const palettes = [
    ['#152836', '#0c161e', '#a2e0d2'],
    ['#2a1e2e', '#110e16', '#e0bfa2'],
    ['#1b2d2a', '#0c1514', '#a2d9c8'],
    ['#232638', '#0e1018', '#b8c8e8'],
  ]
  const [c1, c2, glow] = palettes[Math.abs(hash) % palettes.length]
  const initial = (title.trim()[0] || 'W').toUpperCase().replace(/[<>&"]/g, '')
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 640 400"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stop-color="${c1}"/><stop offset="100%" stop-color="${c2}"/></linearGradient><radialGradient id="r" cx="76%" cy="32%" r="58%"><stop offset="0%" stop-color="${glow}" stop-opacity="0.28"/><stop offset="100%" stop-color="${glow}" stop-opacity="0"/></radialGradient></defs><rect width="640" height="400" fill="url(#g)"/><rect width="640" height="400" fill="url(#r)"/><text x="480" y="255" text-anchor="middle" font-family="Georgia,serif" font-size="220" fill="${glow}" fill-opacity="0.16">${initial}</text></svg>`
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`
}

function CoverImage({ src, alt }: { src: string; alt: string }) {
  const [failed, setFailed] = useState(false)
  const fallback = useMemo(() => fallbackArtUri(alt), [alt])
  useEffect(() => { setFailed(false) }, [src])
  return <img src={failed ? fallback : src} alt={alt} onError={() => setFailed(true)} />
}

function BookPosterCard({ api, book, width, onSelect }: {
  api: URL
  book: CinemaBook
  width?: number
  onSelect: () => void
}) {
  const coverUrl = new URL(book.coverPath, api).href
  const subtitle = book.author ? `${book.author} · ${book.library}` : book.library
  return <ClickableCard padding={0} width={width} elevation="med" label={book.title} onClick={onSelect}>
    <Overlay scrim="dark" position="bottom" align="start" content={
      <VStack gap={0.5} padding={3}>
        <Text weight="bold" maxLines={1}>{book.title}</Text>
        <Text type="supporting" color="secondary" maxLines={1}>
          {book.progressPercent > 0 ? `${book.progressPercent}% · ${subtitle}` : subtitle}
        </Text>
      </VStack>
    }>
      <AspectRatio ratio={16 / 9.5} fit="cover">
        <CoverImage src={coverUrl} alt={book.title} />
      </AspectRatio>
    </Overlay>
  </ClickableCard>
}

function TvStandaloneReader({ api, book, onClose }: {
  api: URL
  book: OpenTvBook
  onClose: () => void
}) {
  const [href, setHref] = useState(book.href)
  const [text, setText] = useState(book.text)
  const [wpm, setWpm] = useState(DEFAULT_WPM)
  const [playing, setPlaying] = useState(false)
  const [loadingSection, setLoadingSection] = useState(false)
  const [status, setStatus] = useState('')
  const playBtn = useRef<HTMLButtonElement>(null)

  const words = useMemo(() => readingWords(text), [text])
  const initialIndex = useMemo(() => {
    if (!words.tokens.length) return 0
    const found = words.tokens.findIndex(t => t.end > book.offset)
    return found >= 0 ? found : 0
  }, [words, book.offset])
  const [wordIndex, setWordIndex] = useState(initialIndex)

  useEffect(() => {
    if (href === book.href) setWordIndex(initialIndex)
    else setWordIndex(0)
  }, [href, book.href, initialIndex])

  useEffect(() => { playBtn.current?.focus() }, [playing])

  useEffect(() => {
    if (!playing || !words.tokens.length) return
    const ms = Math.max(40, Math.round(60000 / wpm))
    const timer = window.setInterval(() => {
      setWordIndex(prev => {
        if (prev + 1 >= words.tokens.length) {
          setPlaying(false)
          return prev
        }
        return prev + 1
      })
    }, ms)
    return () => window.clearInterval(timer)
  }, [playing, wpm, words.tokens.length])

  const token = words.tokens[wordIndex]
  const [before, focus, after] = focusParts(token?.text ?? '')
  const sectionPos = book.sections.findIndex(s => s.href === href)
  const progress = words.tokens.length > 0 ? Math.min(100, Math.round(((wordIndex + 1) / words.tokens.length) * 100)) : 0

  const saveCheckpoint = useCallback(async (targetHref = href, targetOffset = token?.start ?? 0) => {
    try {
      await fetch(new URL(`display/editions/${encodeURIComponent(book.editionId)}/progress`, api), {
        method: 'PUT',
        headers: {'Content-Type': 'application/json'},
        body: JSON.stringify({href: targetHref, offset: targetOffset}),
      })
    } catch {
      // Keep reading uninterrupted if checkpoint sync fails transiently.
    }
  }, [api, book.editionId, href, token?.start])

  const saveAndExit = useCallback(async () => {
    setPlaying(false)
    await saveCheckpoint()
    onClose()
  }, [onClose, saveCheckpoint])

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape' || event.key === 'Backspace') {
        event.preventDefault()
        void saveAndExit()
      } else if (event.key === ' ') {
        event.preventDefault()
        setPlaying(prev => {
          if (prev) void saveCheckpoint()
          return !prev
        })
      } else if (!playing && event.key === 'ArrowLeft') {
        setWordIndex(prev => Math.max(0, prev - 1))
      } else if (!playing && event.key === 'ArrowRight') {
        setWordIndex(prev => Math.min(Math.max(0, words.tokens.length - 1), prev + 1))
      } else if (event.key === 'ArrowUp') {
        setWpm(v => Math.min(1200, v + 25))
      } else if (event.key === 'ArrowDown') {
        setWpm(v => Math.max(100, v - 25))
      }
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [playing, saveAndExit, saveCheckpoint, words.tokens.length])

  async function switchSection(step: -1 | 1) {
    for (let i = sectionPos + step; i >= 0 && i < book.sections.length; i += step) {
      const next = book.sections[i]
      if (next.length <= 0) continue
      setPlaying(false)
      setLoadingSection(true)
      setStatus('')
      try {
        const res = await fetch(new URL(`display/editions/${encodeURIComponent(book.editionId)}/section?href=${encodeURIComponent(next.href)}`, api))
        if (!res.ok) throw new Error()
        const payload = await res.json() as {href: string; text: string}
        setHref(payload.href)
        setText(payload.text)
        setWordIndex(0)
        void saveCheckpoint(payload.href, 0)
      } catch {
        setStatus('Could not load that section.')
      } finally {
        setLoadingSection(false)
      }
      return
    }
  }

  const hasPrev = book.sections.slice(0, Math.max(0, sectionPos)).some(s => s.length > 0)
  const hasNext = book.sections.slice(sectionPos + 1).some(s => s.length > 0)

  return <Layout height="fill" contentWidth={1280}
    header={<LayoutHeader>
      <TopNav label="WordPerch TV Reader"
        heading={<Heading level={1}>WordPerch TV</Heading>}
        endContent={<HStack gap={2} vAlign="center">
          <StatusDot variant={playing ? 'success' : 'accent'} isPulsing={playing} label={playing ? 'Playing' : 'Paused'} />
          <Text type="supporting" color="secondary">{wpm} WPM</Text>
        </HStack>} />
    </LayoutHeader>}
    content={<LayoutContent><VStack gap={4} padding={4} minHeight="78vh" vAlign="between">
      <VStack gap={2}>
        <HStack hAlign="between" vAlign="end" wrap="wrap" gap={3}>
          <VStack gap={0.5}>
            <Text type="label" color="accent">Cinema reading · Section {Math.max(1, sectionPos + 1)} of {book.sections.length}</Text>
            <Heading level={2} type="display-1">{book.title}</Heading>
          </VStack>
          {book.author && <Text type="large" color="secondary">{book.author}</Text>}
        </HStack>
        <ProgressBar label="Section progress" isLabelHidden variant="accent" value={progress} max={100} />
      </VStack>

      <VStack gap={4} paddingBlock={4}>
        <Divider variant="subtle" />
        {loadingSection ? <HStack gap={3} hAlign="center" vAlign="center" paddingBlock={6}>
          <Spinner size="md" />
          <Text role="status" type="large" color="secondary">Loading section…</Text>
        </HStack> : <Text as="p" type="display-2" display="block" justify="center" data-tv-word>
          {before}<Text as="span" type="inherit" color="accent"><strong>{focus}</strong></Text>{after}
        </Text>}
        <Divider variant="subtle" />
      </VStack>

      <VStack gap={3} hAlign="center">
        {status && <Text role="status" color="secondary">{status}</Text>}
        <HStack gap={3} hAlign="center" wrap="wrap">
          <Button ref={playBtn} variant="primary" label={playing ? 'Pause' : 'Play'} onClick={() => {
            if (playing) {
              setPlaying(false)
              void saveCheckpoint()
            } else {
              setPlaying(true)
            }
          }} />
          {hasPrev && !playing && <Button label="Previous section" variant="secondary" onClick={() => void switchSection(-1)} />}
          {hasNext && !playing && <Button label="Next section" variant="secondary" onClick={() => void switchSection(1)} />}
          <Button label="Save and back" variant="secondary" onClick={() => void saveAndExit()} />
        </HStack>
        {!playing && <HStack gap={2} hAlign="center">
          <Button label="Slower" variant="ghost" isDisabled={wpm <= 100} onClick={() => setWpm(v => Math.max(100, v - 25))} />
          <Button label="Faster" variant="ghost" isDisabled={wpm >= 1200} onClick={() => setWpm(v => Math.min(1200, v + 25))} />
        </HStack>}
      </VStack>
    </VStack></LayoutContent>} />
}

export function TvCinema({ api, deviceName, statusMessage, onDisconnect }: {
  api: URL
  deviceName: string
  statusMessage?: string
  onDisconnect: () => void
}) {
  const [tab, setTab] = useState<TvTab>('Home')
  const [home, setHome] = useState<CinemaHome>()
  const [loading, setLoading] = useState(true)
  const [search, setSearch] = useState('')
  const [query, setQuery] = useState('')
  const [selectedBook, setSelectedBook] = useState<CinemaBook>()
  const [bookDetail, setBookDetail] = useState<BookDetailPayload>()
  const [activeEnrichment, setActiveEnrichment] = useState<CinemaEnrichment>()
  const [activeNote, setActiveNote] = useState<CinemaNote>()
  const [activeBoard, setActiveBoard] = useState<CinemaBoard>()
  const [openBookState, setOpenBookState] = useState<OpenTvBook>()
  const [opening, setOpening] = useState(false)
  const [error, setError] = useState('')

  const loadHome = useCallback(async (searchQuery: string, signal?: AbortSignal) => {
    setLoading(true)
    setError('')
    try {
      const url = new URL('display/home', api)
      if (searchQuery) url.searchParams.set('query', searchQuery)
      const res = await fetch(url, {signal})
      if (!res.ok) throw new Error()
      const data = await res.json() as CinemaHome
      if (!signal?.aborted) setHome(data)
    } catch {
      if (!signal?.aborted) setError('Could not load your library on this TV.')
    } finally {
      if (!signal?.aborted) setLoading(false)
    }
  }, [api])

  useEffect(() => {
    const abort = new AbortController()
    void loadHome(query, abort.signal)
    return () => abort.abort()
  }, [loadHome, query])

  useEffect(() => {
    setBookDetail(undefined)
    setActiveEnrichment(undefined)
    if (!selectedBook) return
    const abort = new AbortController()
    void fetch(new URL(`display/books/${encodeURIComponent(selectedBook.id)}/detail`, api), {signal: abort.signal})
      .then(async res => {
        if (res.ok && !abort.signal.aborted) setBookDetail(await res.json() as BookDetailPayload)
      })
      .catch(() => {})
    return () => abort.abort()
  }, [api, selectedBook])

  async function openForReading(book: CinemaBook) {
    if (opening) return
    setOpening(true)
    setError('')
    try {
      const res = await fetch(new URL(`display/books/${encodeURIComponent(book.id)}/open`, api), {
        method: 'POST',
        headers: {'Content-Type': 'application/json'},
        body: '{}',
      })
      if (!res.ok) throw new Error()
      setOpenBookState(await res.json() as OpenTvBook)
    } catch {
      setError('Could not open this book for TV reading.')
    } finally {
      setOpening(false)
    }
  }

  if (openBookState) {
    return <TvStandaloneReader api={api} book={openBookState} onClose={() => {
      setOpenBookState(undefined)
      void loadHome(query)
    }} />
  }

  function submitSearch(event: FormEvent) {
    event.preventDefault()
    setQuery(search.trim())
  }

  const featured = home?.featured ?? home?.books[0]
  const navCenter = <SegmentedControl label="WordPerch TV navigation" size="sm" value={tab}
    onChange={value => {
      setSelectedBook(undefined)
      setActiveEnrichment(undefined)
      setActiveNote(undefined)
      setActiveBoard(undefined)
      setTab(value as TvTab)
    }}>
    <SegmentedControlItem value="Home" label="Home" />
    <SegmentedControlItem value="Library" label="Library" />
    <SegmentedControlItem value="Notebook" label="Notebook" />
    <SegmentedControlItem value="Boards" label="Boards" />
  </SegmentedControl>

  const navEnd = <HStack gap={3} vAlign="center">
    <HStack gap={1.5} vAlign="center">
      <StatusDot variant="success" isPulsing label="Connected" />
      <Heading level={6} color="secondary">Display connected</Heading>
    </HStack>
    <Button label="Disconnect display" variant="ghost" onClick={onDisconnect} />
  </HStack>

  const exploreCategories = ['Chapter recap', 'The cast', 'Chapter quiz', 'Your notebook'] as const

  return <Layout height="fill" contentWidth={1280}
    header={<LayoutHeader>
      <TopNav label="WordPerch TV" heading={<Heading level={1}>WordPerch TV</Heading>}
        centerContent={navCenter} endContent={navEnd} />
    </LayoutHeader>}
    content={<LayoutContent><VStack gap={3} padding={3}>
      {error && <Card variant="muted" padding={3}><Text role="alert">{error}</Text></Card>}
      {statusMessage && <Text role="status" color="secondary">{statusMessage}</Text>}
      {opening && <HStack gap={2} vAlign="center"><Spinner size="sm" /><Text role="status" color="secondary">Preparing cinema reader…</Text></HStack>}

      {loading && !home ? <VStack gap={3} hAlign="center" vAlign="center" minHeight="65vh">
        <Spinner size="lg" />
        <Text role="status" type="large" color="secondary">Loading your library…</Text>
      </VStack> : activeNote ? <VStack gap={4} maxWidth={860}>
        <Text type="label" color="accent">{activeNote.bookTitle} · {activeNote.chapter}</Text>
        <Heading level={2} type="display-1">{activeNote.title}</Heading>
        <Divider variant="subtle" />
        <Text type="large">{activeNote.body}</Text>
        <HStack gap={3}>
          <Button variant="primary" label="Back to notebook" onClick={() => setActiveNote(undefined)} />
        </HStack>
      </VStack> : activeBoard ? <VStack gap={4} maxWidth={860}>
        <Text type="label" color="accent">{activeBoard.kind} · {activeBoard.bookTitle}</Text>
        <Heading level={2} type="display-1">{activeBoard.title}</Heading>
        {activeBoard.subtitle && <Text type="large" color="secondary">{activeBoard.subtitle}</Text>}
        <Divider variant="subtle" />
        <HStack gap={3}>
          <Button variant="primary" label="Back to boards" onClick={() => setActiveBoard(undefined)} />
        </HStack>
      </VStack> : activeEnrichment && selectedBook ? <VStack gap={4} maxWidth={880}>
        <Text type="label" color="accent">{activeEnrichment.category} · {selectedBook.title}</Text>
        <Heading level={2} type="display-1">{activeEnrichment.title}</Heading>
        <Text type="large">{activeEnrichment.valueText}</Text>
        {activeEnrichment.quote && <Card variant="muted" padding={4}>
          <VStack gap={1}>
            <Text type="label" color="secondary">Source passage · {activeEnrichment.quoteHref}</Text>
            <Text color="secondary">“{activeEnrichment.quote}”</Text>
          </VStack>
        </Card>}
        <HStack gap={3}>
          <Button variant="primary" label="Back to book" onClick={() => setActiveEnrichment(undefined)} />
        </HStack>
      </VStack> : selectedBook ? <VStack gap={4}>
        <Card padding={0} elevation="high">
          <Overlay scrim="dark" position="fill" align="start" content={
            <VStack gap={2} padding={5} maxWidth={640} vAlign="end">
              <Text type="label" color="accent">Reading on WordPerch</Text>
              <Heading level={2} type="display-1">{selectedBook.title}</Heading>
              <Text type="large" color="secondary">
                {selectedBook.author ? `${selectedBook.author} · ${selectedBook.library}` : selectedBook.library}
                {selectedBook.progressPercent > 0 ? ` · ${selectedBook.progressPercent}% read` : ''}
              </Text>
              {selectedBook.progressPercent > 0 && <ProgressBar label="Book progress" isLabelHidden variant="accent" value={selectedBook.progressPercent} max={100} />}
              <HStack gap={3} wrap="wrap">
                <Button variant="primary" label="Read on TV" isDisabled={!home?.canRead || opening} onClick={() => void openForReading(selectedBook)} />
                <Button label="Back to library" variant="secondary" onClick={() => setSelectedBook(undefined)} />
              </HStack>
            </VStack>
          }>
            <AspectRatio ratio={16 / 4.8} fit="cover">
              <CoverImage src={new URL(selectedBook.coverPath, api).href} alt={selectedBook.title} />
            </AspectRatio>
          </Overlay>
        </Card>
        <VStack gap={2}>
          <Heading level={3}>Explore your book</Heading>
          <Grid columns={{minWidth: 210}} gap={3}>
            {exploreCategories.map(category => {
              const items = category === 'Your notebook'
                ? []
                : (bookDetail?.enrichments ?? []).filter(item => item.category === category)
              const count = category === 'Your notebook' ? (bookDetail?.notes.length ?? 0) : items.length
              const subtitle = category === 'Your notebook'
                ? (count === 1 ? '1 saved note' : `${count} saved notes`)
                : (count > 0 ? `${count} spoiler-safe ${count === 1 ? 'entry' : 'entries'}` : 'Read more to unlock')
              return <ClickableCard key={category} padding={4} elevation="med" label={category}
                isDisabled={count === 0}
                onClick={() => {
                  if (category === 'Your notebook') {
                    const firstNote = bookDetail?.notes[0]
                    if (firstNote) setActiveNote(firstNote)
                  } else if (items[0]) {
                    setActiveEnrichment(items[0])
                  }
                }}>
                <VStack gap={1}>
                  <Text type="label" color="accent">{category}</Text>
                  <Text weight="bold">{category}</Text>
                  <Text type="supporting" color="secondary">{subtitle}</Text>
                </VStack>
              </ClickableCard>
            })}
          </Grid>
        </VStack>
      </VStack> : tab === 'Home' ? (featured ? <VStack gap={3}>
        <Card padding={0} elevation="high">
          <Overlay scrim="dark" position="fill" align="start" content={
            <VStack gap={1.5} padding={4} maxWidth={620} vAlign="end">
              <Text type="label" color="accent">{featured.progressPercent > 0 ? 'Continue reading' : 'Featured in your library'}</Text>
              <Heading level={2} type="display-1">{featured.title}</Heading>
              <Text type="large" color="secondary">
                {featured.author ? `${featured.author} · ${featured.library}` : featured.library}
                {featured.progressPercent > 0 ? ` · ${featured.progressPercent}% read` : ''}
              </Text>
              {featured.progressPercent > 0 && <ProgressBar label="Reading progress" isLabelHidden variant="accent" value={featured.progressPercent} max={100} />}
              <HStack gap={3} wrap="wrap">
                <Button variant="primary" label="Read on TV" isDisabled={!home?.canRead || opening} onClick={() => void openForReading(featured)} />
                <Button label="Book details" variant="secondary" onClick={() => setSelectedBook(featured)} />
              </HStack>
            </VStack>
          }>
            <AspectRatio ratio={16 / 4.6} fit="cover">
              <CoverImage src={new URL(featured.coverPath, api).href} alt={featured.title} />
            </AspectRatio>
          </Overlay>
        </Card>

        {home && home.books.length > 0 && <VStack gap={1.5}>
          <Heading level={3}>Your library</Heading>
          <Carousel gap={3} hasEdgeFade hasSnap aria-label="Your library">
            {home.books.map(book => <BookPosterCard key={book.id} api={api} book={book} width={220}
              onSelect={() => setSelectedBook(book)} />)}
          </Carousel>
        </VStack>}
      </VStack> : <VStack gap={4} minHeight="65vh" vAlign="center" maxWidth={760}>
        <Text type="label" color="accent">Connected · {deviceName}</Text>
        <Heading level={2} type="display-1">Ready for your library</Heading>
        <Text type="large" color="secondary">
          Add EPUB books in Kavita or open any book on your phone and choose Read together on WordPerch TV.
        </Text>
        <HStack gap={3}>
          <Button variant="primary" label="Refresh library" onClick={() => void loadHome(query)} />
          <Button label="Disconnect display" variant="secondary" onClick={onDisconnect} />
        </HStack>
      </VStack>) : tab === 'Library' ? <VStack gap={4}>
        <VStack gap={1}>
          <Text type="label" color="accent">Your collection</Text>
          <Heading level={2} type="display-1">Library</Heading>
        </VStack>
        <form onSubmit={submitSearch}>
          <HStack gap={2} vAlign="end" wrap="wrap">
            <TextInput label="Search titles and authors" type="search" value={search} onChange={setSearch} />
            <Button variant="primary" label="Search" type="submit" />
            {query && <Button label="Clear" variant="ghost" type="button" onClick={() => { setSearch(''); setQuery('') }} />}
          </HStack>
        </form>
        {home && home.books.length > 0 ? <Grid columns={{minWidth: 230}} gap={4}>
          {home.books.map(book => <BookPosterCard key={book.id} api={api} book={book}
            onSelect={() => setSelectedBook(book)} />)}
        </Grid> : <Text role="status" color="secondary">No books found in your authorized Kavita libraries.</Text>}
      </VStack> : tab === 'Notebook' ? <VStack gap={4}>
        <VStack gap={1}>
          <Text type="label" color="accent">Your reading notes</Text>
          <Heading level={2} type="display-1">Notebook</Heading>
        </VStack>
        <HStack gap={6} vAlign="start" wrap="wrap">
          {featured && <Card padding={0} width={360} elevation="med">
            <Overlay scrim="dark" position="bottom" align="start" content={
              <VStack gap={0.5} padding={4}>
                <Heading level={3} type="display-1">{featured.title}</Heading>
                <Text type="supporting" color="secondary">{featured.author ?? featured.library}</Text>
              </VStack>
            }>
              <AspectRatio ratio={16 / 10} fit="cover">
                <CoverImage src={new URL(featured.coverPath, api).href} alt={featured.title} />
              </AspectRatio>
            </Overlay>
          </Card>}
          <VStack gap={2} maxWidth={720}>
            <Heading level={3}>Filed thoughts</Heading>
            <Divider variant="subtle" />
            {home && home.notes.length > 0 ? <List aria-label="Filed thoughts">
              {home.notes.map(note => <ListItem key={note.id} label={note.title}
                description={`${note.bookTitle} · ${note.chapter}`}
                onClick={() => setActiveNote(note)} />)}
            </List> : <Text color="secondary">No saved study notes yet. Notes you save while reading appear here automatically.</Text>}
          </VStack>
        </HStack>
      </VStack> : <VStack gap={4}>
        <VStack gap={1}>
          <Text type="label" color="accent">Saved visuals</Text>
          <Heading level={2} type="display-1">Boards</Heading>
        </VStack>
        <Divider variant="subtle" />
        {home && home.boards.length > 0 ? <Grid columns={{minWidth: 260}} gap={4}>
          {home.boards.map(board => <ClickableCard key={board.id} padding={4} elevation="med" label={board.title}
            onClick={() => setActiveBoard(board)}>
            <VStack gap={1}>
              <Text type="label" color="accent">{board.kind}</Text>
              <Heading level={3}>{board.title}</Heading>
              <Text type="supporting" color="secondary">{board.bookTitle}{board.subtitle ? ` · ${board.subtitle}` : ''}</Text>
            </VStack>
          </ClickableCard>)}
        </Grid> : <Text color="secondary">No saved visual boards yet.</Text>}
      </VStack>}
    </VStack></LayoutContent>} />
}
