import { chapterAt, firstReadableChapter } from './epub'
import { importEpubToLibrary } from './import-book'
import { bookFromInput, createLibrary, kavitaBookId, type Book, type BookProgress } from './library'
import { clampWpm, createReader, DEFAULT_WPM, type Reader } from './reader'
import { Gateway, GatewayError, type CatalogEntry, type Connection, type Locator, type Mirror } from './kavita'
import { cached } from './storage'
import { focusParts } from './focus'
import { progressFromReader, shouldSaveProgress } from './progress'
import { matchSpokenBooks, shelfItems, shelfLabels, viewShelf, type ShelfScope, type ShelfSort } from './shelf'
import { pageAt, paginate } from './pages'
import { startCadence } from './cadence'
import { createPaceTest, paceReportLines } from './pace-test'
import { APP_VERSION } from './version'
import { readingIndex, readingWords, wordPosition, type ReadingWords } from './words'
import { DEFAULT_WORD_SIZE, glassesPlaybackSize, STYLED_WPM_LIMIT, WORD_SIZES, type WordSize } from './word-image'
import { readLaunchBook, writeLaunchBook } from './launch-book'

type Active = {book: Book; reader: Reader; words: ReadingWords} & ReturnType<typeof bookLayout>
export type HeadsetFrame = {word: string; status: string; titles?: string; lines?: string[]; wordSize?: WordSize; nextWord?: string | null}
type Output = (frame: HeadsetFrame) => Promise<void>
type GlassesAdjustment = 'reading-speed' | 'text-size'
type Action = 'pace-test' | 'toggle' | 'slower' | 'faster' | 'rewind' | 'advance' | 'chapters' | 'library' | 'recent' | 'downloaded' | 'browse' | 'resume-book' | 'pause' | 'exit' | GlassesAdjustment
const PAGE_WORDS = 270
const BROWSE_WORDS = 50
const GLASSES_ROWS = 4
const PROFILE = 'flowread.connection.v1'
const ACTIVE_BOOK = 'flowread.active.v1'
const OUTBOX = 'flowread.outbox.v1'
const HEADSET_CHECKPOINT = 'flowread.headset-checkpoint.v1'
const GLASSES_WPM_PREF = 'flowread.glasses.default-wpm'
const GLASSES_WORD_SIZE_PREF = 'flowread.glasses.word-size'
const WPM_STEP = 10
const FALLBACK_URL = import.meta.env.VITE_FLOWREAD_GATEWAY || ''
const timestamp = (time: number | string | undefined) => {
  const numeric = typeof time === 'string' ? Number(time) : time
  if (numeric && Number.isFinite(numeric)) return numeric < 1e12 ? numeric * 1000 : numeric
  return typeof time === 'string' ? Date.parse(time) || 0 : 0
}
const read = <T,>(key: string, fallback: T): T => {
  try { return JSON.parse(localStorage.getItem(key) ?? 'null') ?? fallback } catch { return fallback }
}
const write = (key: string, value: unknown) => localStorage.setItem(key, JSON.stringify(value))
const tailnetMessage = 'Connect to Tailscale on your phone to access Kavita.'
const contentsFor = (book: Book) => book.contents ?? book.chapters.map(({title, startIndex}) => ({title, startIndex, level: 0}))
const legacySpines = (book: Book) => book.chapters.flatMap(chapter => chapter.spineIndex ?
  [{spineIndex: chapter.spineIndex, startIndex: chapter.startIndex}] : [])
const spineStarts = (book: Book) => book.spines ?? legacySpines(book)
function bookLayout(book: Book, words: ReadingWords) {
  // EPUB navigation and older bookmarks are stored in whitespace coordinates.
  const boundary = (index: number) => words.legacyStarts[index] ?? words.tokens.length
  const chapters = book.chapters.map(chapter => {
    const startIndex = boundary(chapter.startIndex)
    return {...chapter, startIndex, wordCount: boundary(chapter.startIndex + chapter.wordCount) - startIndex}
  })
  const contents = contentsFor(book).map(chapter => ({...chapter, startIndex: boundary(chapter.startIndex)}))
  return {chapters, contents, pages: paginate(book.text, words.tokens, chapters, PAGE_WORDS),
    headings: new Set(book.headings?.map(boundary))}
}
function duration(words: number, wpm: number) {
  if (words > 0 && words < wpm) return '<1 min'
  const minutes = Math.ceil(words / wpm)
  return minutes >= 60 ? `${Math.floor(minutes / 60)}h ${minutes % 60}m` : `${minutes} min`
}
function node<K extends keyof HTMLElementTagNameMap>(tag: K, className: string, content?: string) {
  const el = document.createElement(tag)
  el.className = className
  if (content !== undefined) el.textContent = content
  return el
}

export function mount({native}: {native: boolean}) {
  document.querySelector('#app')!.innerHTML = `
    <main>
      <section id="shelf" aria-labelledby="library-title">
        <header class="masthead"><span class="brand">Wordperch <small class="build-version">${APP_VERSION}</small></span><button id="connection" class="quiet">Library settings</button></header>
        <div class="shelf-heading"><h1 id="library-title">Library</h1><button id="refresh" class="quiet">Refresh</button></div>
        <div id="continue"></div>
        <nav id="shelf-scopes" aria-label="Library views">
          <button data-scope="all" aria-pressed="true">All books</button><button data-scope="recent" aria-pressed="false">History</button><button data-scope="downloaded" aria-pressed="false">Downloaded</button>
        </nav>
        <input id="search" type="search" aria-label="Search library" placeholder="Search by title or author">
        <div class="shelf-controls"><span id="book-count" aria-live="polite"></span>
          <select id="shelf-sort" aria-label="Sort books"><option value="title">Title A–Z</option><option value="author">Author A–Z</option><option value="recent">Last opened</option></select>
          <button id="shelf-layout" aria-label="Switch to cover grid">Covers</button>
        </div>
        <p id="shelf-status" class="status" role="status"></p>
        <div id="books" class="books"></div>
        <footer><button id="import" class="quiet">Import an EPUB</button><input id="file" type="file" accept=".epub,application/epub+zip" hidden></footer>
      </section>
      <section id="reader" hidden aria-labelledby="reader-title">
        <header class="reader-bar"><button id="back" class="quiet">Library</button><div><span id="reader-title"></span><small id="reader-chapter"></small></div><button id="toc" class="quiet">Chapters</button></header>
        <div id="live" class="live"><span id="playing-word"></span><span id="mirror-label"></span><button id="end-mirror" class="quiet" hidden>Read on iPhone</button></div>
        <article id="page" aria-label="Book text"></article>
        <nav class="page-nav" aria-label="Reader pages"><button id="previous-page">Previous</button><span id="page-position"></span><button id="next-page">Next</button></nav>
        <section class="transport" aria-label="Playback">
          <div class="statistics"><span id="chapter-progress"></span><span id="book-progress"></span></div>
          <div class="transport-row"><button id="rewind" aria-label="Previous sentence">Back a sentence</button><button id="play" class="primary">Play</button><button id="advance" aria-label="Next sentence">Next sentence</button></div>
          <div class="pace"><button id="slower" aria-label="Slower">−</button><input id="wpm" type="number" min="100" max="600" step="1" aria-label="Words per minute"><span>WPM</span><button id="faster" aria-label="Faster">+</button><button id="type-size" aria-label="Change text size">Aa</button></div>
          <p class="status" id="glasses-speed-note" role="status"></p>
          <p class="status" id="reader-status" role="status"></p>
        </section>
      </section>
      <details class="pace-result" id="pace-result" hidden><summary>Last 505 WPM test</summary><p id="pace-report"></p></details>
      <dialog id="setup"><form id="connection-form">
        <header><h2>Connect Kavita</h2><button type="button" id="close-setup" class="quiet">Close</button></header>
        <label>Private library address<input id="server" type="url" required placeholder="https://library.example.ts.net" autocomplete="url"></label>
        <p id="setup-status" class="status" role="status"></p><button class="primary" type="submit">Connect</button>
      </form></dialog>
      <dialog id="chapters"><header><h2>Chapters</h2><button class="quiet" id="close-chapters">Close</button></header><div id="chapter-list"></div></dialog>
    </main>`

  const el = <T extends HTMLElement = HTMLElement>(id: string) => document.getElementById(id)! as T
  const library = createLibrary()
  const shelf = el('shelf'), view = el('reader'), article = el('page')
  const fileInput = el<HTMLInputElement>('file'), search = el<HTMLInputElement>('search')
  const wpm = el<HTMLInputElement>('wpm'), setup = el<HTMLDialogElement>('setup')
  const chapters = el<HTMLDialogElement>('chapters')
  const localOnly = new URLSearchParams(location.search).has('phone')
  const savedProfile = read<(Connection & {token?: string}) | null>(PROFILE, null)
  let profile = savedProfile?.url ? {url: savedProfile.url} : FALLBACK_URL ? {url: FALLBACK_URL} : null
  if (savedProfile?.token !== undefined) write(PROFILE, profile)
  let gateway = profile ? new Gateway(profile) : null
  const catalogKey = (url: string) => `library:${url}`
  const canUseHeadset = !native && !localOnly
  let catalog = canUseHeadset && gateway ? read<CatalogEntry[]>(catalogKey(gateway.url), []) : []
  let books: Book[] = []
  let active: Active | null = null
  let output: Output | null = null
  let usedHeadset = false
  let startupInteraction = false
  let resumeStatus: 'looking' | 'empty' | 'unavailable' | undefined
  let resuming = false
  let launchCopy: Book | undefined
  let downloadJob: AbortController | undefined
  let downloading: HeadsetFrame | undefined
  let catalogRequest: {server: Gateway; promise: Promise<void>} | undefined
  let lastCatalogSync = 0
  let catalogIssue = false
  let syncRetry: number | undefined
  let retryMs = 4000
  let playlist = false
  let picker = false
  let pickerIndex = 0
  let pickerMode: 'library' | 'chapters' | 'words' = 'library'
  let pickerScope: ShelfScope = 'all'
  let spokenQuery: string | undefined
  let voiceOverlay: HeadsetFrame | undefined
  let adjustment: {kind: GlassesAdjustment; resume: boolean; enteringFast?: boolean} | undefined
  const rememberedSize = read<WordSize>(GLASSES_WORD_SIZE_PREF, DEFAULT_WORD_SIZE)
  let glassesWordSize = WORD_SIZES.includes(rememberedSize) ? rememberedSize : DEFAULT_WORD_SIZE
  let defaultGlassesWpm = clampWpm(read(GLASSES_WPM_PREF, DEFAULT_WPM))
  let shelfScope: ShelfScope = 'all'
  let shelfSort = read<ShelfSort>('flowread.shelf-sort', 'title')
  let shelfLayout = read<'list' | 'grid'>('flowread.shelf-layout', 'list')
  let cancelCadence: (() => void) | undefined
  let tickSequence = 0
  let measuredPace: {target: number; sent: number} | undefined
  let displayError: string | undefined
  const pendingBookmarks = new Map<string, BookProgress>()
  let persistingBookmarks = false
  let writing = false
  let mirrorInFlight = false
  let queuedFrame: Omit<Mirror, 'time'> | undefined
  let mirrorAbort: AbortController | undefined
  let following = false
  let ignoredMirrorBook = ''
  let mirrorIdleSince = 0
  let pageKey = ''
  let highlight: HTMLElement | null = null
  let bookCardsVersion = 0
  let fontScale = read('flowread.font-scale', 0)
  const getBook = (id: string) => books.find(book => book.kavitaId === id && book.source === gateway?.url) ??
    (launchCopy?.kavitaId === id && launchCopy.source === gateway?.url ? launchCopy : undefined)

  const reportKey = 'flowread.pace-test.result.v1'
  function showPaceReport(text: string) {
    el('pace-result').hidden = !text
    el('pace-report').textContent = text
  }
  showPaceReport(read(reportKey, ''))
  const paceTest = createPaceTest(frame => {
    if (!output) return Promise.reject(new Error('Glasses disconnected'))
    return output(frame)
  }, report => {
    const lines = [APP_VERSION + ' · ' + new Date().toLocaleString(), ...paceReportLines(report)]
    if (report.rate !== null) lines.push((report.elapsedMs / 1000).toFixed(2) + ' s from first to last acceptance')
    if (report.p95SendMs !== null) lines.push('Bridge response P95 ' + report.p95SendMs + ' ms')
    const text = lines.join('\n')
    showPaceReport(text)
    try { write(reportKey, text) } catch { /* Keep the result available in this session. */ }
  })

  function updateFont() {
    article.style.fontSize = `${20 + fontScale * 2}px`
  }
  updateFont()

  async function cover(image: HTMLImageElement, entry: CatalogEntry) {
    if (!gateway || !entry.cover) return
    const server = gateway
    const key = `cover:${server.url}:${entry.id}`
    try {
      const blob = await cached.read<Blob>(key) ?? await server.cover(entry.id)
      if (!image.isConnected || server !== gateway) return
      const handle = URL.createObjectURL(blob)
      image.onload = image.onerror = () => URL.revokeObjectURL(handle)
      image.src = handle
      image.hidden = false
      void cached.write(key, blob).catch(() => {})
    } catch { /* The title remains visible and usable offline. */ }
  }

  let coverObserver: IntersectionObserver | null = null
  const allBooks = () => shelfItems(catalog, books, gateway?.url)
  const glassesBooks = () => spokenQuery !== undefined ? matchSpokenBooks(allBooks(), spokenQuery) : viewShelf(allBooks(), pickerScope, 'title')

  function drawShelf() {
    coverObserver?.disconnect()
    const cards = el('books')
    const shelfVersion = ++bookCardsVersion
    const query = search.value.trim()
    const items = allBooks()
    const visible = viewShelf(items, shelfScope, shelfSort, query)
    const count = visible.length
    el('book-count').textContent = `${count} ${count === 1 ? 'book' : 'books'}`
    el<HTMLSelectElement>('shelf-sort').value = shelfSort
    el<HTMLSelectElement>('shelf-sort').hidden = shelfScope === 'recent'
    for (const button of el('shelf-scopes').querySelectorAll('button')) {
      button.setAttribute('aria-pressed', String(button.dataset.scope === shelfScope))
    }
    el('shelf-layout').textContent = shelfLayout === 'grid' ? 'List' : 'Covers'
    el('shelf-layout').setAttribute('aria-label', shelfLayout === 'grid' ? 'Switch to list view' : 'Switch to cover grid')
    cards.dataset.layout = shelfLayout
    const continued = el('continue')
    continued.replaceChildren()
    const lastBook = viewShelf(items, 'recent', 'recent')[0]?.book
    if (lastBook && !query && shelfScope === 'all') {
      const button = node('button', 'continue-card')
      button.append(node('small', '', 'Continue reading'), node('strong', '', lastBook.title))
      button.onclick = () => void openBook(lastBook)
      continued.append(button)
    }
    cards.replaceChildren()
    if (!visible.length) {
      cards.append(node('p', 'empty', query ? 'No matching books.' : shelfScope === 'recent' ? 'Books you open appear here.' :
        shelfScope === 'downloaded' ? 'Books you download appear here.' : gateway ? 'No books in this view.' : 'Connect Kavita to see your books.'))
    }
    coverObserver = typeof IntersectionObserver === 'undefined' ? null : new IntersectionObserver(items => {
      for (const item of items) {
        if (!item.isIntersecting) continue
        coverObserver?.unobserve(item.target)
        const image = item.target.firstElementChild as HTMLImageElement
        const entry = catalog.find(book => book.id === image.dataset.id)
        if (entry && shelfVersion === bookCardsVersion) void cover(image, entry)
      }
    }, {rootMargin: '180px'})
    for (const {entry, book} of visible) {
      const card = node('button', 'book-card')
      const art = node('div', 'cover')
      art.style.setProperty('--hue', String([...entry.title].reduce((value, ch) => (value + ch.charCodeAt(0)) % 360, 30)))
      const image = node('img', '')
      image.hidden = true
      image.alt = ''
      image.dataset.id = entry.id
      art.append(image, node('span', '', entry.title))
      const info = node('div', 'book-info')
      info.append(node('strong', '', entry.title))
      if (entry.author) info.append(node('span', 'author', entry.author))
      const percent = book ? Math.floor(100 * book.progress.index / Math.max(1, book.totalWords)) : 0
      const status = book?.progress.complete ? 'Finished' : percent ? `${percent}% read · Downloaded` : book ? 'Downloaded' : 'In Kavita'
      info.append(node('small', 'availability', status))
      card.append(art, info)
      card.onclick = () => void (book ? openBook(book) : download(entry, card))
      cards.append(card)
      if (entry.cover && coverObserver) coverObserver.observe(art)
      else if (entry.cover) void cover(image, entry)
    }
  }

  async function loadBooks() {
    const saved = await library.list()
    // Preserve in-memory progress while a slow IndexedDB request catches up.
    const current = new Map(books.map(book => [book.id, book]))
    books = saved.map(book => {
      const live = current.get(book.id)
      return live && live.edition === book.edition && live.updatedAt > book.updatedAt ? live : book
    })
    const currentBook = active?.book
    if (currentBook && !books.some(book => book.id === currentBook.id)) books.push(currentBook)
    drawShelf()
  }

  function rememberCatalog(url: string, entries: CatalogEntry[]) {
    if (canUseHeadset) {
      try { write(catalogKey(url), entries) } catch { /* IndexedDB retains the catalogue. */ }
    }
  }

  function replaceCatalog(entries: CatalogEntry[]) {
    const selected = picker && pickerMode === 'library' ? glassesBooks()[pickerIndex]?.entry.id : undefined
    catalog = entries
    if (selected) {
      const index = glassesBooks().findIndex(item => item.entry.id === selected)
      if (index >= 0) pickerIndex = index
    }
  }

  async function loadCatalogCache() {
    const server = gateway
    if (!server) return
    const original = catalog
    const stored = await cached.read<CatalogEntry[]>(catalogKey(server.url))
    if (gateway !== server || catalog !== original || !stored) return
    replaceCatalog(stored)
    rememberCatalog(server.url, stored)
    drawShelf()
    if (output && (!active || picker)) void publish().catch(() => {})
  }

  function retrySync() {
    if (!gateway || syncRetry !== undefined || (document.hidden && usedHeadset && !output)) return
    syncRetry = window.setTimeout(() => {
      syncRetry = undefined
      if (!document.hidden || !usedHeadset || output) void refreshCatalog()
    }, retryMs)
    retryMs = Math.min(60000, retryMs * 2)
  }

  function refreshCatalog() {
    const server = gateway
    if (!server) return Promise.resolve()
    if (catalogRequest?.server === server) return catalogRequest.promise
    if (syncRetry !== undefined) window.clearTimeout(syncRetry)
    syncRetry = undefined
    const promise = updateCatalog(server).finally(() => {
      if (catalogRequest?.promise === promise) catalogRequest = undefined
    })
    catalogRequest = {server, promise}
    return promise
  }

  function refreshIfStale() {
    if (catalogIssue || Date.now() - lastCatalogSync >= 60000) void refreshCatalog()
    else void flush().catch(() => {})
  }

  async function updateCatalog(server: Gateway) {
    if (!catalog.length && !books.length) el('shelf-status').textContent = 'Loading Kavita…'
    try {
      const list = await server.library()
      if (gateway !== server) return
      replaceCatalog(list)
      lastCatalogSync = Date.now()
      catalogIssue = false
      rememberCatalog(server.url, list)
      void cached.write(catalogKey(server.url), list).catch(() => {})
      el('shelf-status').textContent = ''
      drawShelf()
      if (output && (!active || picker)) void publish().catch(() => {})
      if (output && resumeStatus === 'unavailable') void restoreRecentBook()
      void flush().catch(() => {})
    } catch (error) {
      if (gateway !== server) return
      catalogIssue = true
      el('shelf-status').textContent = error instanceof GatewayError && error.status === 403
        ? error.message : 'Kavita is unavailable. Check Tailscale. Downloaded books are ready to read.'
      if (output && (!active || picker)) void publish().catch(() => {})
      retrySync()
    }
  }

  async function reload() {
    void loadBooks().catch(() => {})
    void loadCatalogCache().catch(() => {})
    await refreshCatalog()
  }

  async function download(entry: CatalogEntry, button?: HTMLButtonElement, glasses = false, resume?: Locator): Promise<Book | undefined> {
    const server = gateway
    if (downloadJob || !server) return
    const job = new AbortController()
    downloadJob = job
    if (button) button.disabled = true
    el('shelf-status').textContent = `Downloading ${entry.title}…`
    try {
      if (glasses) {
        downloading = {word: 'Opening book', lines: [entry.title], status: 'Tap to cancel'}
        void publish().catch(() => {})
      }
      const id = kavitaBookId(server.url, entry.id)
      let book = getBook(entry.id)
      if (!book) {
        let wait: number | undefined
        try {
          book = await Promise.race([library.get(id).catch(() => undefined),
            new Promise<undefined>(resolve => { wait = window.setTimeout(resolve, 300) })])
        } finally { if (wait !== undefined) window.clearTimeout(wait) }
      }
      if (job.signal.aborted || gateway !== server || (resume && startupInteraction)) return
      if (!book) {
        const input = await server.book(entry, job.signal)
        if (job.signal.aborted || gateway !== server || (resume && startupInteraction)) return
        book = bookFromInput(id, input, getBook(entry.id))
        void library.add(input).catch(() => {})
      }
      downloadJob = undefined
      downloading = undefined
      el('shelf-status').textContent = ''
      await openBook(resume ? bookWithLocator(book, resume) : book)
      return book
    } catch (error) {
      if (job.signal.aborted || gateway !== server) return
      el('shelf-status').textContent = error instanceof GatewayError && error.status === 403
        ? error.message : 'Download failed. Check Tailscale and tap the book to try again.'
      if (glasses) void output?.({word: 'Download failed', lines: [entry.title], status: 'Check Tailscale · Tap to retry'}).catch(() => {})
    } finally {
      if (downloadJob === job) {
        downloadJob = undefined
        downloading = undefined
      }
      if (button) button.disabled = false
    }
  }

  function cancelDownload() {
    if (!downloadJob) return
    downloadJob.abort()
    downloadJob = undefined
    downloading = undefined
    el('shelf-status').textContent = ''
  }

  function bookWithLocator(book: Book, position: Locator) {
    if (book.edition !== position.edition || position.savedAt <= (book.progress.savedAt ?? 0)) return book
    return {...book, progress: {snapshot: '', index: position.index, textOffset: position.textOffset, wpm: position.wpm,
      complete: Boolean(position.complete), savedAt: position.savedAt}}
  }

  async function restoreRecentBook(local?: Book) {
    if (resuming || !output || (!local && active)) return
    resuming = true
    const server = gateway
    const generation = openGeneration
    const untouched = () => output && !startupInteraction && generation === openGeneration && gateway === server
    try {
      if (!local) {
        resumeStatus = 'looking'
        await publish()
      }
      const position = await server?.recentPosition()
      if (!untouched()) return
      if (!position) {
        if (!active) resumeStatus = 'empty'
      } else {
        const checkpoint = read<{id: string; progress: BookProgress} | null>(HEADSET_CHECKPOINT, null)
        const localSavedAt = Math.max(local?.lastOpenedAt ?? 0, local?.progress.savedAt ?? 0,
          checkpoint && checkpoint.id === local?.id ? checkpoint.progress.savedAt ?? 0 : 0)
        if (local && (position.savedAt <= localSavedAt || (local.source === server?.url && local.kavitaId === position.id))) return
        const saved = getBook(position.id)
        if (saved?.edition === position.edition) {
          await openBook(bookWithLocator(saved, position))
          return
        }
        const entry = catalog.find(book => book.id === position.id) ??
          {id: position.id, title: position.title || 'Your last book', author: '', cover: false}
        if (await download(entry, undefined, true, position)) return
        if (!active && untouched()) resumeStatus = 'unavailable'
      }
    } catch {
      if (!active && untouched()) resumeStatus = 'unavailable'
    } finally {
      resuming = false
      if (untouched() && resumeStatus && !active) {
        if (resumeStatus === 'unavailable') retrySync()
        void publish().catch(() => {})
      }
    }
  }

  async function choosePosition(book: Book) {
    const local = book.progress
    if (!gateway || !book.kavitaId || book.source !== gateway.url) return local
    try {
      const {exact, kavita} = await gateway.position(book)
      const savedAt = Math.max(local.savedAt ?? 0, exact?.savedAt ?? 0)
      if (kavita && kavita.device !== 'FlowRead' && timestamp(kavita.timestamp) > savedAt &&
          kavita.spine !== exact?.spine) {
        const chapter = spineStarts(book).find(chapter => chapter.spineIndex === kavita.spine)
        if (chapter) return {...local, snapshot: '', index: chapter.startIndex, textOffset: undefined, complete: false, savedAt: timestamp(kavita.timestamp)}
      }
      if (exact?.edition === book.edition && exact && exact.savedAt > (local.savedAt ?? 0)) {
        return {...local, snapshot: '', index: exact.index, textOffset: exact.textOffset, wpm: exact.wpm,
          complete: Boolean(exact.complete), savedAt: exact.savedAt}
      }
    } catch { /* Use the local position while offline. */ }
    return local
  }

  let openGeneration = 0
  let readerEdits = 0
  let lastSaveIndex = -1
  const attemptedLayouts = new Set<string>()
  async function upgradeLayout(book: Book, generation: number) {
    if (book.contents || !book.kavitaId || !gateway || book.source !== gateway.url || attemptedLayouts.has(book.id)) return
    attemptedLayouts.add(book.id)
    try {
      const entry = catalog.find(candidate => candidate.id === book.kavitaId) ??
        {id: book.kavitaId, title: book.title, author: book.author, cover: false}
      const updated = await library.updateLayout(book.id, await gateway.book(entry))
      if (!updated || !active || openGeneration !== generation) return
      Object.assign(active, {book: updated, ...bookLayout(updated, active.words)})
      pageKey = ''
      draw(true)
    } catch { attemptedLayouts.delete(book.id) }
  }
  async function openBook(book: Book, mirror?: Mirror) {
    cancelDownload()
    resumeStatus = undefined
    const generation = ++openGeneration
    stop()
    measuredPace = undefined
    adjustment = undefined
    if (active && !following) saveInBackground()
    if (!mirror) {
      book = {...book, lastOpenedAt: Date.now()}
      books = [book, ...books.filter(entry => entry.id !== book.id)]
    }
    const headsetCheckpoint = read<{id: string; edition?: string; progress: BookProgress} | null>(HEADSET_CHECKPOINT, null)
    const state = headsetCheckpoint?.id === book.id && headsetCheckpoint.edition === book.edition &&
      (headsetCheckpoint.progress.savedAt ?? 0) > (book.progress.savedAt ?? 0) ? headsetCheckpoint.progress : book.progress
    const words = readingWords(book.text)
    const position = mirror ?? (state.savedAt || state.index || state.textOffset !== undefined ? state :
      {index: firstReadableChapter(book.chapters)?.startIndex ?? 0})
    const index = readingIndex(words, position)
    const useDefaultSpeed = usedHeadset && !state.snapshot && !state.savedAt && !state.index && state.wpm === DEFAULT_WPM
    const reader = createReader(words, {resume: {index, wpm: mirror?.wpm ?? (useDefaultSpeed ? defaultGlassesWpm : state.wpm), paused: true,
      complete: !mirror && state.complete}})
    active = {book, reader, words, ...bookLayout(book, words)}
    following = Boolean(mirror)
    lastSaveIndex = index
    picker = false
    if (mirror) playlist = mirror.playing
    try { write(ACTIVE_BOOK, book.id) } catch { /* Keep this session open if storage is unavailable. */ }
    shelf.hidden = true
    view.hidden = false
    pageKey = ''
    draw(true)
    if (!mirror) {
      if (canUseHeadset && (launchCopy?.id !== book.id || launchCopy.edition !== book.edition)) {
        writeLaunchBook(book)
        launchCopy = book
      }
      void library.markOpened(book.id).catch(() => {})
      void upgradeLayout(book, generation)
      const editsAtOpen = readerEdits
      void choosePosition(book).then(position => {
        if (openGeneration !== generation || readerEdits !== editsAtOpen || playlist || following) return
        if ((position.savedAt ?? 0) <= (state.savedAt ?? 0)) return
        reader.actions.jumpTo(readingIndex(words, position))
        reader.actions.adjustWpm(position.wpm - reader.getState().wpm)
        reader.actions.pause()
        active!.book = {...active!.book, progress: position}
        draw(true)
        void publish().catch(pauseOnError)
      })
      await publish().catch(pauseOnError)
    }
  }

  function viewPage(force: boolean) {
    if (!active) return
    const {book, reader, words: {tokens}, pages, headings} = active
    const {index} = reader.getState()
    const page = pages[pageAt(pages, index)]
    if (!page) return
    const {start: first, end} = page
    const key = `${book.id}:${first}`
    if (key !== pageKey) {
      const fragment = document.createDocumentFragment()
      let paragraph = headings.has(first) ? node('h2', 'book-heading') : node('p', '')
      for (let i = first; i < end; i += 1) {
        const token = tokens[i]
        const previous = tokens[i - 1]
        const between = previous ? book.text.slice(previous.end, token.start) : ''
        if (i > first && between.includes('\n')) {
          fragment.append(paragraph)
          paragraph = headings.has(i) ? node('h2', 'book-heading') : node('p', '')
        }
        if (paragraph.childNodes.length) paragraph.append(between)
        const word = node('span', 'word', token.text)
        word.dataset.index = String(i)
        paragraph.append(word)
      }
      fragment.append(paragraph)
      article.replaceChildren(fragment)
      article.scrollTop = 0
      pageKey = key
      highlight = null
      el('page-position').textContent = `${page.number} / ${page.count}`
      el<HTMLButtonElement>('previous-page').disabled = first === 0
      el<HTMLButtonElement>('next-page').disabled = end === tokens.length
    }
    const word = article.querySelector<HTMLElement>(`[data-index="${index}"]`)
    if (word !== highlight) {
      if (highlight) {
        highlight.classList.remove('current')
        highlight.textContent = highlight.textContent
      }
      highlight = word
      if (highlight) {
        highlight.classList.add('current')
        showFocus(highlight, highlight.textContent ?? '')
      }
    }
    if (word && (playlist || force)) {
      const bounds = article.getBoundingClientRect()
      const target = word.getBoundingClientRect()
      if (target.top < bounds.top + 32 || target.bottom > bounds.bottom - 32) {
        article.scrollTop += target.top - bounds.top - article.clientHeight * 0.37
      }
    }
  }

  function showFocus(element: HTMLElement, text: string) {
    const [before, letter, after] = focusParts(text)
    element.replaceChildren(before, node('strong', 'focus-letter', letter), after)
  }

  function draw(force = false) {
    if (!active || (document.hidden && output)) return
    const {reader, book} = active
    const state = reader.getState()
    const chapter = chapterAt(active.chapters, state.index)
    const bookLeft = state.complete ? 0 : state.totalWords - state.index
    const chapterLeft = state.complete || !chapter ? 0 : chapter.startIndex + chapter.wordCount - state.index
    el('reader-title').textContent = book.title
    el('reader-chapter').textContent = chapter?.title ?? ''
    showFocus(el('playing-word'), state.frame.current ?? '')
    el('mirror-label').textContent = following ? (playlist ? 'Playing on glasses' : 'Paused on glasses') : ''
    el('end-mirror').hidden = !following
    el('play').textContent = playlist ? 'Pause' : state.complete ? 'Read again' : 'Play'
    el<HTMLButtonElement>('play').disabled = following
    if (document.activeElement !== wpm) wpm.value = String(state.wpm)
    const speedNote = el('glasses-speed-note')
    const hint = output || following
      ? state.wpm > STYLED_WPM_LIMIT ? 'Fast mode on glasses · Built-in font' : `Glasses enter fast mode above ${STYLED_WPM_LIMIT} WPM.`
      : ''
    if (speedNote.textContent !== hint) speedNote.textContent = hint
    el('chapter-progress').textContent = chapter ? `Chapter ${Math.round(100 * (1 - chapterLeft / Math.max(1, chapter.wordCount)))}% · ${duration(chapterLeft, state.wpm)} left` : ''
    el('book-progress').textContent = `Book ${Math.round(100 * (1 - bookLeft / Math.max(1, state.totalWords)))}% · ${duration(bookLeft, state.wpm)} left`
    viewPage(force)
  }

  function visiblePicker(): HeadsetFrame {
    if (pickerMode === 'words' && active) {
      const start = Math.max(0, pickerIndex - 3)
      const words = active.words.tokens.slice(start, start + 27).map((token, i) =>
        start + i === pickerIndex ? `›${token.text}‹` : token.text)
      const lines: string[] = []
      for (let i = 0; i < words.length; i += 7) lines.push(words.slice(i, i + 7).join(' '))
      return {word: 'Browse words', lines, status: 'Scroll to move · Tap to set position'}
    }
    const chaptersList = pickerMode === 'chapters'
    const title = chaptersList ? 'Contents' : spokenQuery !== undefined ? 'Search results' : `${shelfLabels[pickerScope]} · ${APP_VERSION}`
    const list = chaptersList && active ? active.contents.map(chapter => `${'  '.repeat(Math.min(2, chapter.level))}${chapter.title}`) :
      glassesBooks().map(({entry, book}) => `${entry.title}${book?.progress.complete ? ' ✓' : ''}`)
    if (!list.length) {
      if (spokenQuery !== undefined) return {word: 'No books found', lines: [spokenQuery || 'No speech detected'], status: 'Use menu to search again'}
      return {word: title, lines: [chaptersList ? 'No chapter entries' : 'No books in this view'],
        status: !chaptersList && pickerScope === 'all' ? 'Tap to refresh · Check Tailscale' : 'Use menu to switch views'}
    }
    pickerIndex = Math.max(0, Math.min(list.length - 1, pickerIndex))
    const start = Math.floor(pickerIndex / GLASSES_ROWS) * GLASSES_ROWS
    const lines = list.slice(start, start + GLASSES_ROWS).map((name, i) => `${start + i === pickerIndex ? '› ' : '  '}${name}`)
    const position = `${pickerIndex + 1}/${list.length}`
    return {word: title, lines, status: catalogIssue && !chaptersList ? `Cached · ${position} · Tap to open` : `${position} · Scroll to browse · Tap to open`}
  }

  async function publish() {
    if (paceTest.phase() !== 'closed' || !output) return
    const session = active
    const playing = playlist
    const generation = tickSequence
    const resumeFrame = resumeStatus ? {word: 'Resume reading', status: {
      looking: 'Looking for your last book', empty: 'No saved book · Tap for library', unavailable: 'Kavita unavailable · Tap to retry',
    }[resumeStatus]} : undefined
    const overlay = voiceOverlay ?? adjustmentFrame() ?? downloading ?? resumeFrame ?? (picker || !session ? visiblePicker() : undefined)
    if (!session) return output(overlay!)
    const {reader} = session
    const state = reader.getState()
    await output(overlay ?? readingFrame(session, state, playing))
    if (session !== active || generation !== tickSequence) return
    mirrorReading(session, playing)
  }

  function adjustmentFrame(): HeadsetFrame | undefined {
    if (!adjustment) return
    const speed = active?.reader.getState().wpm ?? defaultGlassesWpm
    if (adjustment.kind === 'text-size') {
      const range = speed > STYLED_WPM_LIMIT ? ` at up to ${STYLED_WPM_LIMIT} WPM` : ''
      return {word: 'Reading', wordSize: glassesWordSize, titles: 'Text size',
        status: `${glassesWordSize} px${range}\nScroll to adjust · Tap done`}
    }
    const font = speed > STYLED_WPM_LIMIT ? 'Fast mode · Built-in font' : `Fast mode above ${STYLED_WPM_LIMIT} WPM`
    return {word: `${speed} WPM`, titles: adjustment.enteringFast ? 'Entering fast mode' : 'Reading speed',
      status: `${font}\nScroll to adjust · Tap done`}
  }

  function mirrorReading({book, reader, words}: Active, playing: boolean) {
    if (!gateway || book.source !== gateway.url || !book.kavitaId || !book.edition) return
    const {index, wpm} = reader.getState()
    queuedFrame = {id: book.kavitaId, edition: book.edition, ...wordPosition(words, index), wpm, active: true, playing,
      sentWpm: !playing && measuredPace?.target === wpm ? measuredPace.sent : undefined,
      displayBuild: APP_VERSION, displayError}
    void sendMirror()
  }

  function readingFrame({book, chapters}: Active, state: ReturnType<Reader['getState']>, playing: boolean): HeadsetFrame {
    const chapter = chapterAt(chapters, state.index)
    const bookLeft = state.complete ? 0 : state.totalWords - state.index
    const chapterLeft = state.complete || !chapter ? 0 : chapter.startIndex + chapter.wordCount - state.index
    const actual = measuredPace?.target === state.wpm ? measuredPace.sent : undefined
    const estimateWpm = actual ? Math.min(actual, state.wpm) : state.wpm
    const remaining = [chapter ? `Ch ${Math.round(100 * (1 - chapterLeft / Math.max(1, chapter.wordCount)))}% ${duration(chapterLeft, estimateWpm)}` : '',
      `Book ${Math.round(state.progress * 100)}% ${duration(bookLeft, estimateWpm)}`].filter(Boolean).join(' · ')
    const mode = state.complete ? 'Finished' : 'Paused'
    const pace = actual ? `${actual} WPM sent · ${state.wpm} target` : `${state.wpm} WPM target`
    const status = playing ? '' : `${mode} · ${pace}\n${remaining}`
    const titles = playing ? '' : [book.title, chapter?.title].filter(Boolean).join('\n')
    return {word: state.frame.current ?? 'Wordperch', status, titles, wordSize: glassesPlaybackSize(state.wpm, glassesWordSize),
      nextWord: playing ? state.frame.next : undefined}
  }

  async function sendMirror() {
    if (!gateway || mirrorInFlight) return
    mirrorInFlight = true
    try {
      while (queuedFrame) {
        const frame = queuedFrame
        queuedFrame = undefined
        await gateway.sendMirror(frame).catch(() => {})
      }
    } finally { mirrorInFlight = false }
  }

  function stopClock() {
    tickSequence += 1
    cancelCadence?.()
    cancelCadence = undefined
  }

  function stop() {
    stopClock()
    playlist = false
    active?.reader.actions.pause()
  }

  function pauseOnError() {
    stop()
    draw()
    if (usedHeadset && active) mirrorReading(active, false)
    el('reader-status').textContent = output ? 'Glasses paused. Tap to retry.' : 'Glasses disconnected.'
    saveInBackground()
  }

  function schedule() {
    stopClock()
    const session = active
    if (!playlist || !session || following) return
    const generation = tickSequence
    const {baseDwellMs: dwell, wpm} = session.reader.getState()
    const recentSends = [performance.now()]
    measuredPace = undefined
    cancelCadence = startCadence(dwell, async () => {
      if (generation !== tickSequence || session !== active) return false
      const previous = session.reader.getState().index
      const state = session.reader.tick()
      if (state.complete) playlist = false
      try {
        await publish()
      } catch {
        if (session === active && generation === tickSequence) {
          session.reader.actions.jumpTo(previous)
          pauseOnError()
        }
        return false
      }
      if (session !== active || generation !== tickSequence) return false
      if (state.complete) stop()
      else if (output) {
        recentSends.push(performance.now())
        if (recentSends.length > 25) recentSends.shift()
        if (recentSends.length >= 9) {
          const interval = (recentSends.at(-1)! - recentSends[0]) / (recentSends.length - 1)
          measuredPace = {target: wpm, sent: Math.round(60000 / interval)}
        }
      }
      if (!output || !document.hidden) draw()
      if (shouldSaveProgress({force: false, complete: state.complete, index: state.index, lastSavedIndex: lastSaveIndex})) saveInBackground()
      return !state.complete
    })
  }

  function saveInBackground() {
    if (!active || following) return
    const {book, reader, words, chapters} = active
    const state = reader.getState()
    const savedAt = Date.now()
    const position = wordPosition(words, state.index)
    const checkpoint = {...progressFromReader(reader), ...position, savedAt}
    const updated = {...book, progress: checkpoint, updatedAt: savedAt}
    active.book = updated
    books = books.map(entry => entry.id === book.id ? updated : entry)
    if (usedHeadset) {
      try { write(HEADSET_CHECKPOINT, {id: book.id, edition: book.edition, progress: checkpoint}) } catch { /* IndexedDB still has the checkpoint. */ }
    }
    lastSaveIndex = state.index
    const spine = chapterAt(spineStarts(book), position.index)?.spineIndex
    pendingBookmarks.set(book.id, checkpoint)
    void persistBookmarks()
    if (book.kavitaId && book.source && book.edition && spine) {
      try {
        const queue = read<Record<string, Locator>>(OUTBOX, {})
        queue[book.id] = {id: book.kavitaId, edition: book.edition, ...position, wpm: state.wpm,
          fraction: state.progress, spine, savedAt, complete: state.complete,
          title: book.title, chapter: chapterAt(chapters, state.index)?.title}
        write(OUTBOX, queue)
        void flush().catch(() => {})
      } catch { /* A full local cache should not interrupt playback. */ }
    }
  }

  async function persistBookmarks() {
    if (persistingBookmarks) return
    persistingBookmarks = true
    try {
      while (pendingBookmarks.size) {
        const [id, checkpoint] = pendingBookmarks.entries().next().value!
        await library.updateProgress(id, checkpoint)
        if (pendingBookmarks.get(id) === checkpoint) pendingBookmarks.delete(id)
      }
    } catch { /* Retry the latest checkpoint the next time the app saves or wakes. */ }
    finally { persistingBookmarks = false }
  }

  async function flush() {
    const server = gateway
    if (!server || writing) return
    const source = `kavita:${server.url}:`
    writing = true
    try {
      for (const [key, locator] of Object.entries(read<Record<string, Locator>>(OUTBOX, {}))) {
        if (gateway !== server) break
        if (!key.startsWith(source)) continue
        let synced = false
        try {
          const result = await server.checkpoint(locator)
          synced = Boolean(result.kavitaSynced)
        } catch (error) {
          synced = error instanceof GatewayError && error.status === 409
        }
        const current = read<Record<string, Locator>>(OUTBOX, {})
        if (synced && current[key]?.savedAt === locator.savedAt) {
          delete current[key]
          write(OUTBOX, current)
        }
      }
    } finally {
      writing = false
      if (gateway === server) {
        if (Object.keys(read<Record<string, Locator>>(OUTBOX, {})).some(key => key.startsWith(source))) retrySync()
        else if (!catalogIssue && !resuming && resumeStatus !== 'unavailable') retryMs = 4000
      } else void flush().catch(() => {})
    }
  }

  function showChapters() {
    if (!active) return
    const list = el('chapter-list')
    list.replaceChildren()
    const current = chapterAt(active.chapters, active.reader.getState().index)
    for (const chapter of active.contents) {
      const button = node('button', 'chapter-button', chapter.title)
      button.style.setProperty('--depth', String(Math.min(3, chapter.level)))
      if (chapter.startIndex === current?.startIndex && chapter.title === current.title) button.setAttribute('aria-current', 'location')
      button.onclick = () => { chapters.close(); void seek(chapter.startIndex) }
      list.append(button)
    }
    chapters.showModal()
    list.querySelector('[aria-current="location"]')?.scrollIntoView({block: 'nearest'})
  }

  async function seek(index: number) {
    if (!active || following) return
    readerEdits += 1
    stop()
    active.reader.actions.jumpTo(index)
    active.reader.actions.pause()
    draw(true)
    await publish().catch(pauseOnError)
    saveInBackground()
  }

  async function back(scope: ShelfScope = 'all') {
    cancelDownload()
    resumeStatus = undefined
    openGeneration += 1
    stop()
    saveInBackground()
    if (output && gateway && active?.book.kavitaId && active.book.edition) {
      queuedFrame = {id: active.book.kavitaId, edition: active.book.edition,
        ...wordPosition(active.words, active.reader.getState().index), wpm: active.reader.getState().wpm, active: false, playing: false}
      void sendMirror()
    }
    active = null
    following = false
    picker = true
    pickerMode = 'library'
    pickerScope = scope
    spokenQuery = undefined
    pickerIndex = 0
    shelfScope = scope
    view.hidden = true
    shelf.hidden = false
    playlist = false
    write(ACTIVE_BOOK, '')
    drawShelf()
    void loadBooks().catch(() => {})
    refreshIfStale()
    await publish().catch(() => {})
  }

  function changeWordSize(direction: number) {
    const index = WORD_SIZES.indexOf(glassesWordSize)
    glassesWordSize = WORD_SIZES[Math.max(0, Math.min(WORD_SIZES.length - 1, index + direction))]
    write(GLASSES_WORD_SIZE_PREF, glassesWordSize)
  }

  async function action(command: Action, glasses = false) {
    if (command === 'pace-test' && output) {
      stop()
      readerEdits++
      cancelDownload()
      adjustment = undefined
      voiceOverlay = undefined
      draw()
      if (active) { mirrorReading(active, false); saveInBackground() }
      await paceTest.open(glassesWordSize)
      return
    }
    if (paceTest.phase() !== 'closed') {
      if (command === 'toggle') {
        await paceTest.tap()
        if (paceTest.phase() === 'closed') await publish()
        return
      }
      if (command === 'advance' || command === 'rewind') return
      paceTest.close()
    }
    if (glasses && command === 'toggle' && resumeStatus && !downloading && !adjustment && !voiceOverlay) {
      if (resumeStatus === 'empty') { await back(); return }
      startupInteraction = false
      void restoreRecentBook()
      return
    }
    if (glasses && downloading && ['rewind', 'advance', 'toggle'].includes(command)) {
      cancelDownload()
      if (resumeStatus === 'looking') resumeStatus = 'unavailable'
      if (command === 'toggle') { await publish(); return }
    }
    if (voiceOverlay && command !== 'exit') {
      voiceOverlay = undefined
      if (command === 'toggle') { await publish(); return }
    }
    if (glasses && (command === 'reading-speed' || command === 'text-size')) {
      adjustment = {kind: command, resume: adjustment?.resume ?? playlist}
      readerEdits += 1
      stop()
      draw()
      await publish().catch(pauseOnError)
      return
    }
    if (adjustment) {
      if (glasses && (command === 'rewind' || command === 'advance')) {
        const direction = command === 'rewind' ? 1 : -1
        if (adjustment.kind === 'text-size') {
          changeWordSize(direction)
          measuredPace = undefined
        } else {
          const previous = active?.reader.getState().wpm ?? defaultGlassesWpm
          const speed = clampWpm(previous + direction * WPM_STEP)
          adjustment.enteringFast = previous <= STYLED_WPM_LIMIT && speed > STYLED_WPM_LIMIT
          if (active) {
            active.reader.actions.adjustWpm(speed - previous)
            draw()
            saveInBackground()
          } else {
            defaultGlassesWpm = speed
            write(GLASSES_WPM_PREF, speed)
          }
        }
        await publish().catch(pauseOnError)
        return
      }
      const resume = adjustment.resume
      adjustment = undefined
      if (glasses && command === 'toggle') {
        if (resume && active && !picker && !following) {
          active.reader.actions.resume()
          playlist = true
        }
        draw()
        await publish().catch(pauseOnError)
        schedule()
        saveInBackground()
        return
      }
    }
    if (glasses && picker && ['rewind', 'advance', 'toggle'].includes(command)) {
      const direction = command === 'rewind' ? -1 : 1
      if (command !== 'toggle') {
        if (pickerMode === 'words' && active) {
          pickerIndex = Math.max(0, Math.min(active.words.tokens.length - 1, pickerIndex + direction * BROWSE_WORDS))
        } else pickerIndex += direction
      } else if (pickerMode === 'words' && active) {
        picker = false
        await seek(pickerIndex)
        return
      }
      else if (pickerMode === 'chapters' && active) {
        const chapter = active.contents[pickerIndex]
        if (chapter) {
          picker = false
          await seek(chapter.startIndex)
          return
        }
      } else {
        const selected = glassesBooks()[pickerIndex]
        if (selected?.book) { await openBook(selected.book); return }
        if (selected && !downloadJob) {
          void download(selected.entry, undefined, true)
          return
        }
        if (!selected && pickerScope === 'all' && spokenQuery === undefined) void reload()
      }
      await publish()
      return
    }
    if (command === 'library' || command === 'recent' || command === 'downloaded') {
      await back(command === 'library' ? 'all' : command)
      return
    }
    if (command === 'exit') {
      cancelDownload()
      resumeStatus = undefined
      stop()
      saveInBackground()
      if (output && active?.book.kavitaId && active.book.edition) {
        queuedFrame = {id: active.book.kavitaId, edition: active.book.edition, ...wordPosition(active.words, active.reader.getState().index),
          wpm: active.reader.getState().wpm, active: false, playing: false}
        void sendMirror()
      }
      return
    }
    if (!active || following) return
    if (usedHeadset && !output && command === 'toggle') {
      pauseOnError()
      return
    }
    readerEdits += 1
    if (command === 'chapters') {
      stop()
      if (glasses) {
        const current = chapterAt(active.chapters, active.reader.getState().index)
        picker = true
        pickerMode = 'chapters'
        pickerIndex = Math.max(0, active.contents.findIndex(chapter => chapter.startIndex === current?.startIndex && chapter.title === current.title))
      }
      else showChapters()
    } else if (command === 'resume-book') {
      picker = false
    } else if (glasses && (command === 'browse' || command === 'rewind' || command === 'advance')) {
      const {index} = active.reader.getState()
      if (command === 'browse' || !playlist) {
        stop()
        picker = true
        pickerMode = 'words'
        pickerIndex = index
      } else {
        active.reader.actions.adjustWpm(command === 'rewind' ? WPM_STEP : -WPM_STEP)
      }
    } else if (command === 'toggle') {
      if (playlist) stop()
      else {
        if (active.reader.getState().complete) active.reader.actions.restart()
        active.reader.actions.resume()
        playlist = true
      }
    } else if (command === 'rewind') active.reader.actions.rewindSentence()
    else if (command === 'advance') active.reader.actions.nextSentence()
    else if (command === 'slower') active.reader.actions.adjustWpm(-WPM_STEP)
    else if (command === 'faster') active.reader.actions.adjustWpm(WPM_STEP)
    else stop()
    await publishReaderChange()
  }

  async function publishReaderChange() {
    stopClock()
    draw()
    await publish().catch(pauseOnError)
    schedule()
    saveInBackground()
  }

  function stepPage(direction: number) {
    if (!active) return
    const {index} = active.reader.getState()
    const page = active.pages[pageAt(active.pages, index) + direction]
    if (page) void seek(page.start)
  }

  function startMirror() {
    mirrorAbort?.abort()
    if (!native || !gateway) return
    const server = gateway
    const abort = new AbortController()
    mirrorAbort = abort
    let after = '0'
    const run = async () => {
      while (!abort.signal.aborted) {
        try {
          const frame = await server.mirror(after, abort.signal)
          if (abort.signal.aborted) return
          if (!frame) {
            if (following && playlist && Date.now() - mirrorIdleSince > 12000) { stop(); draw() }
            continue
          }
          mirrorIdleSince = Date.now()
          after = frame.time
          if (!frame.active) {
            ignoredMirrorBook = ''
            if (following) { stop(); following = false; draw(); saveInBackground() }
            continue
          }
          if (ignoredMirrorBook === frame.id || (!following && shelf.hidden && active?.book.kavitaId !== frame.id)) continue
          let local = getBook(frame.id)
          if (!local) {
            const entry = catalog.find(book => book.id === frame.id)
            if (!entry) continue
            const input = await server.book(entry)
            if (input.edition !== frame.edition || abort.signal.aborted) continue
            local = await library.add(input)
            books = await library.list()
          }
          if (local.edition !== frame.edition) continue
          if (!following || active?.book.id !== local.id) await openBook(local, frame)
          else {
            active.reader.actions.jumpTo(readingIndex(active.words, frame))
            active.reader.actions.adjustWpm(frame.wpm - active.reader.getState().wpm)
            active.reader.actions.pause()
            playlist = frame.playing
            draw()
          }
        } catch {
          if (following) { stop(); following = false; draw() }
          if (!abort.signal.aborted) await new Promise(resolve => setTimeout(resolve, 1800))
        }
      }
    }
    void run()
  }

  for (const [id, name] of Object.entries({play: 'toggle', rewind: 'rewind', advance: 'advance', slower: 'slower', faster: 'faster', back: 'library', toc: 'chapters'})) {
    el(id).onclick = () => void action(name as Action)
  }
  el('end-mirror').onclick = () => {
    ignoredMirrorBook = active?.book.kavitaId ?? ''
    stop()
    following = false
    draw()
    // A passive mirror leaves the glasses' saved location under their control.
  }
  el('previous-page').onclick = () => stepPage(-1)
  el('next-page').onclick = () => stepPage(1)
  el('type-size').onclick = () => { fontScale = fontScale === 4 ? -2 : fontScale + 1; write('flowread.font-scale', fontScale); updateFont() }
  el('close-chapters').onclick = () => chapters.close()
  let touchStart: {x: number; y: number} | undefined
  let suppressTapUntil = 0
  article.addEventListener('touchstart', event => {
    const touch = event.changedTouches[0]
    touchStart = touch ? {x: touch.clientX, y: touch.clientY} : undefined
  }, {passive: true})
  article.addEventListener('touchend', event => {
    const touch = event.changedTouches[0]
    if (!touchStart || !touch || playlist || following) return
    const dx = touch.clientX - touchStart.x
    const dy = touch.clientY - touchStart.y
    if (Math.abs(dx) > 55 && Math.abs(dx) > Math.abs(dy) * 1.5) {
      suppressTapUntil = Date.now() + 180
      stepPage(dx < 0 ? 1 : -1)
    }
    touchStart = undefined
  }, {passive: true})
  article.onclick = event => {
    if (Date.now() < suppressTapUntil) return
    const word = (event.target as HTMLElement).closest<HTMLElement>('[data-index]')
    if (word) void seek(Number(word.dataset.index))
  }
  wpm.onchange = async () => {
    if (!active || following) return
    readerEdits += 1
    const state = active.reader.actions.adjustWpm(Number(wpm.value) - active.reader.getState().wpm)
    wpm.value = String(state.wpm)
    await publishReaderChange()
  }
  el('connection').onclick = () => {
    el<HTMLInputElement>('server').value = profile?.url ?? FALLBACK_URL
    setup.showModal()
  }
  el('close-setup').onclick = () => setup.close()
  el<HTMLFormElement>('connection-form').onsubmit = async event => {
    event.preventDefault()
    el('setup-status').textContent = 'Connecting…'
    try {
      const edited = {url: el<HTMLInputElement>('server').value.trim()}
      const server = new Gateway(edited)
      const list = await server.library()
      cancelDownload()
      gateway = server
      profile = edited
      write(PROFILE, profile)
      rememberCatalog(server.url, list)
      replaceCatalog(list)
      lastCatalogSync = Date.now()
      catalogIssue = false
      void cached.write(catalogKey(server.url), list).catch(() => {})
      setup.close()
      startMirror()
      await reload()
    } catch (error) {
      el('setup-status').textContent = error instanceof GatewayError ? error.message : tailnetMessage
    }
  }
  el('refresh').onclick = () => void reload()
  el('import').onclick = () => fileInput.click()
  fileInput.onchange = async () => {
    const file = fileInput.files?.[0]
    if (!file) return
    try {
      const book = await importEpubToLibrary(library, await file.arrayBuffer(), file.name)
      books = await library.list()
      await openBook(book)
    } catch (error) { el('shelf-status').textContent = error instanceof Error ? error.message : 'This EPUB could not be read.' }
    fileInput.value = ''
  }
  search.oninput = drawShelf
  el('shelf-scopes').onclick = event => {
    const button = (event.target as HTMLElement).closest<HTMLButtonElement>('button[data-scope]')
    if (!button) return
    shelfScope = button.dataset.scope as ShelfScope
    drawShelf()
  }
  el<HTMLSelectElement>('shelf-sort').onchange = event => {
    shelfSort = (event.target as HTMLSelectElement).value as ShelfSort
    write('flowread.shelf-sort', shelfSort)
    drawShelf()
  }
  el('shelf-layout').onclick = () => {
    shelfLayout = shelfLayout === 'grid' ? 'list' : 'grid'
    write('flowread.shelf-layout', shelfLayout)
    drawShelf()
  }
  window.addEventListener('online', () => { void reload(); startMirror() })
  document.addEventListener('visibilitychange', () => {
    if (document.hidden) {
      if (!output && !following && playlist) void action('pause')
      else if (!following) saveInBackground()
    } else { draw(true); void persistBookmarks(); refreshIfStale() }
  })
  window.addEventListener('pagehide', () => { if (usedHeadset) saveInBackground() })
  drawShelf()
  const shelfReady = loadBooks().catch(() => {})
  void loadCatalogCache().catch(() => {})
  void shelfReady.then(startMirror)
  void refreshCatalog()
  return {
    async output(callback: Output) {
      if (!canUseHeadset) return
      output = callback
      const firstLaunch = !usedHeadset
      usedHeadset = true
      el('reader-status').textContent = ''
      const id = read(ACTIVE_BOOK, '')
      if (firstLaunch) launchCopy ??= readLaunchBook()
      const hot = launchCopy && (!id || launchCopy.id === id) ? launchCopy : undefined
      const recent = books.find(book => book.id === id) ?? hot ??
        (firstLaunch ? viewShelf(allBooks(), 'recent', 'recent')[0]?.book : undefined)
      if (!active && recent) {
        const opened = openBook(recent)
        if (firstLaunch) void restoreRecentBook(recent)
        await opened
      }
      else {
        if (firstLaunch && !active) {
          void restoreRecentBook()
          // On older installs, get the requested book directly while the shelf loads.
          const saved = id ? library.get(id).catch(() => undefined) : Promise.resolve(undefined)
          const restore = (book?: Book) => {
            if (!active && output && !startupInteraction && book) void openBook(book).catch(() => {})
          }
          void saved.then(restore)
          void shelfReady.then(() => {
            restore(books.find(book => book.id === id) ?? viewShelf(allBooks(), 'recent', 'recent')[0]?.book)
          })
        } else await publish()
      }
      if (!firstLaunch) refreshIfStale()
    },
    async action(command: Action) { startupInteraction = true; await action(command, true) },
    async startVoiceSearch() {
      paceTest.close()
      startupInteraction = true
      cancelDownload()
      resumeStatus = undefined
      if (!gateway) throw new Error('Connect Kavita on your phone first.')
      adjustment = undefined
      stop()
      draw()
      saveInBackground()
      voiceOverlay = {word: 'Listening', lines: ['Say a book title or author'], status: 'Tap to search'}
      await publish()
    },
    async finishVoiceSearch(audio: ArrayBuffer, signal: AbortSignal) {
      if (!gateway) throw new Error('Connect Kavita on your phone first.')
      voiceOverlay = {word: 'Searching', lines: ['Looking for your book'], status: ''}
      await publish()
      const transcript = await gateway.voiceQuery(audio, signal)
      if (signal.aborted) return
      voiceOverlay = undefined
      picker = true
      pickerMode = 'library'
      pickerIndex = 0
      spokenQuery = transcript
      await publish()
    },
    async voiceError(message: string) {
      voiceOverlay = {word: 'Voice search unavailable', lines: [message], status: 'Tap to return'}
      await publish()
    },
    cancelVoiceSearch() { voiceOverlay = undefined },
    paceTestRunning() { return paceTest.phase() === 'running' },
    reportDisplayError(reason?: string) { displayError = reason },
    reconnectNetwork() { refreshIfStale() },
    disconnect() { if (!output) return; paceTest.close('Disconnected'); output = null; cancelDownload(); voiceOverlay = undefined; adjustment = undefined; pauseOnError() },
  }
}

export type FlowReadApp = ReturnType<typeof mount>
