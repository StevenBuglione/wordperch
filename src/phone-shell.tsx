import { useState } from 'react'
import { flushSync } from 'react-dom'
import { createRoot } from 'react-dom/client'
import { Button } from '@astryxdesign/core/Button'
import { Theme } from '@astryxdesign/core/theme'
import { SegmentedControl, SegmentedControlItem } from '@astryxdesign/core/SegmentedControl'
import { themes, defaultThemeSlug } from './astryx-themes'
import { TextInput } from '@astryxdesign/core/TextInput'
import { APP_VERSION } from './version'

function LibrarySearch({onSearch}: {onSearch: (query: string) => void}) {
  const [value, setValue] = useState('')
  return <TextInput id="search" type="search" label="Search library" isLabelHidden
    width="100%" controlClassName="library-search" placeholder="Search by title or author"
    value={value} hasClear onChange={query => { setValue(query); onSearch(query) }} />
}

const appearanceKey = 'wordperch.appearance'
type Appearance = 'dark' | 'light'

function savedAppearance(): Appearance {
  try { return localStorage.getItem(appearanceKey) === 'light' ? 'light' : 'dark' }
  catch { return 'dark' }
}

function PhoneShell({onSearch}: {onSearch: (query: string) => void}) {
  const [appearance, setAppearance] = useState(savedAppearance)
  function changeAppearance(value: string) {
    const next = value === 'light' ? 'light' : 'dark'
    setAppearance(next)
    try { localStorage.setItem(appearanceKey, next) } catch { /* Keep the theme for this session. */ }
  }
  return <Theme theme={themes[defaultThemeSlug]} mode={appearance}>
  <main>
    <section id="shelf" aria-labelledby="library-title">
      <header className="masthead">
        <div className="brand"><img src="./flowread-icon.png" width="40" height="40" alt="" />Wordperch</div>
        <Button id="connection" variant="ghost" label="Settings" aria-label="Library settings" />
      </header>
      <div className="shelf-heading">
        <h1 id="library-title">Library</h1>
        <Button id="import" label="Import an EPUB" size="lg" />
        <input id="file" type="file" accept=".epub,application/epub+zip" hidden />
      </div>
      <div id="continue"></div>
      <nav id="shelf-scopes" aria-label="Library views">
        <Button variant="ghost" size="lg" data-scope="all" aria-pressed="true" label="All books" />
        <Button variant="ghost" size="lg" data-scope="recent" aria-pressed="false" label="History" />
        <Button variant="ghost" size="lg" data-scope="downloaded" aria-pressed="false" label="Downloaded" />
      </nav>
      <LibrarySearch onSearch={onSearch} />
      <div className="shelf-controls">
        <span id="book-count" aria-live="polite"></span>
        <select id="shelf-sort" aria-label="Sort books">
          <option value="title">Title A–Z</option><option value="author">Author A–Z</option><option value="recent">Last opened</option>
        </select>
        <Button id="shelf-layout" variant="ghost" label="Covers"><span id="shelf-layout-label">Covers</span></Button>
      </div>
      <p id="shelf-status" className="status" role="status"></p>
      <div id="books" className="books"></div>
      <footer className="library-footer">
        <Button id="refresh" variant="ghost" label="Refresh library" />
        <small className="build-version">{APP_VERSION}</small>
      </footer>
    </section>
    <section id="reader" hidden aria-labelledby="reader-title">
      <header className="reader-bar">
        <Button id="back" variant="ghost" label="Library" />
        <div><span id="reader-title"></span><small id="reader-chapter"></small></div>
        <Button id="toc" variant="ghost" label="Chapters" />
      </header>
      <div id="live" className="live">
        <span id="playing-word"></span><span id="mirror-label"></span>
        <Button id="end-mirror" variant="ghost" label="Read on iPhone" hidden />
      </div>
      <article id="page" aria-label="Book text"></article>
      <nav className="page-nav" aria-label="Reader pages">
        <Button id="previous-page" variant="ghost" label="Previous" />
        <span id="page-position"></span>
        <Button id="next-page" variant="ghost" label="Next" />
      </nav>
      <section className="transport" aria-label="Playback">
        <div className="statistics"><span id="chapter-progress"></span><span id="book-progress"></span></div>
        <div className="transport-row">
          <Button id="rewind" size="lg" label="Back a sentence" aria-label="Previous sentence" />
          <Button id="play" size="lg" variant="primary" label="Play"><span id="play-label">Play</span></Button>
          <Button id="advance" size="lg" label="Next sentence" />
        </div>
        <div className="pace">
          <Button id="slower" variant="ghost" label="−" aria-label="Slower" />
          <input id="wpm" type="number" min="100" step="1" aria-label="Words per minute" /><span>WPM</span>
          <Button id="faster" variant="ghost" label="+" aria-label="Faster" />
          <Button id="type-size" label="Aa" aria-label="Change text size" />
        </div>
        <p className="status" id="glasses-speed-note" role="status"></p>
        <p className="status" id="reader-status" role="status"></p>
      </section>
    </section>
    <details className="pace-result" id="pace-result" hidden>
      <summary>Last 505 WPM test</summary><p id="pace-report"></p>
    </details>
    <dialog id="setup">
      <header><h2>Settings</h2><Button id="close-setup" variant="ghost" label="Close" /></header>
      <section className="settings-section" aria-labelledby="appearance-label">
        <h3 id="appearance-label">Appearance</h3>
        <SegmentedControl value={appearance} onChange={changeAppearance} label="Appearance" size="lg" layout="fill">
          <SegmentedControlItem value="dark" label="Dark" />
          <SegmentedControlItem value="light" label="Light" />
        </SegmentedControl>
      </section>
      <form id="connection-form" className="settings-section">
        <h3>Library connection</h3>
        <label>Wordperch gateway URL<input id="server" type="url" required placeholder="https://books.example.org/flowread" autoComplete="url" /></label>
        <label>Gateway access key (optional)<input id="gateway-access-key" type="password" autoComplete="off"
          autoCapitalize="off" spellCheck={false} aria-describedby="gateway-key-hint" /></label>
        <p id="gateway-key-hint" className="status">Wordperch saves the key on this device. Leave it blank if you sign in through Tailscale.</p>
        <p id="setup-status" className="status" role="status"></p>
        <Button type="submit" variant="primary" size="lg" width="100%" label="Connect" />
      </form>
    </dialog>
    <dialog id="chapters"><header><h2>Chapters</h2><Button id="close-chapters" variant="ghost" label="Close" /></header><div id="chapter-list"></div></dialog>
  </main>
  </Theme>
}

export function renderPhoneShell(container: Element, onSearch: (query: string) => void) {
  flushSync(() => createRoot(container).render(<PhoneShell onSearch={onSearch} />))
}
