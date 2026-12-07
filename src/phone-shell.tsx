import type {NativeVoiceReceiver} from './native-voice'
import { useEffect, useState } from 'react'
import { flushSync } from 'react-dom'
import { createRoot } from 'react-dom/client'
import { Button } from '@astryxdesign/core/Button'
import { Theme } from '@astryxdesign/core/theme'
import { SegmentedControl, SegmentedControlItem } from '@astryxdesign/core/SegmentedControl'
import { themes, defaultThemeSlug } from './astryx-themes'
import { TextInput } from '@astryxdesign/core/TextInput'
import { HStack, VStack } from '@astryxdesign/core/Stack'
import { Text } from '@astryxdesign/core/Text'
import { Icon } from '@astryxdesign/core/Icon'
import { AdjustmentsHorizontalIcon, ArrowLeftIcon, ListBulletIcon, BookOpenIcon, ChatBubbleLeftIcon, PencilSquareIcon, PauseIcon, PlayIcon } from '@heroicons/react/24/outline'
import { APP_VERSION } from './version'
import { LibraryOnboarding, type LibrarySource } from './onboarding'
import { DEFAULT_AGENT_NAME, MAX_AGENT_NAME_LENGTH, normalizeAgentName, type VoicePreference } from './agent-name'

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

type PhoneShellProps = {
  onSearch: (query: string) => void
  showGatewayAddress: boolean
  onChooseSource: (source?: LibrarySource) => void
  agentName: string
  onSaveAgentName: (name: string) => boolean
  voicePreference: VoicePreference
  onSaveVoicePreference: (value: VoicePreference) => void
  receiver?:NativeVoiceReceiver
  onVoiceSample: () => Promise<boolean>
  diagnosticLogs: boolean
  onDiagnosticLogs: (enabled: boolean) => void
}

function AgentNameSettings({agentName, onSave}: {agentName: string; onSave: PhoneShellProps['onSaveAgentName']}) {
  const [draft, setDraft] = useState(agentName)
  const [notice, setNotice] = useState('')
  const name = normalizeAgentName(draft)
  const tooLong = [...name].length > MAX_AGENT_NAME_LENGTH
  useEffect(() => {setDraft(agentName)},[agentName])

  return <form className="settings-section" aria-labelledby="agent-settings-title" onSubmit={event => {
    event.preventDefault()
    if (tooLong) return
    const saved = onSave(name)
    setDraft(name)
    setNotice(saved ? 'Agent name saved.' : 'Name updated for this session. This device could not save it.')
  }}>
    <h3 id="agent-settings-title">Reading assistant</h3>
    <VStack gap={2}>
      <TextInput label="Agent name" width="100%" value={draft} placeholder={DEFAULT_AGENT_NAME}
        autoComplete="off" autoCapitalize="words" hasSpellCheck={false} enterKeyHint="done" hasClear
        description="Clear the field and save to restore Wordperch."
        status={tooLong ? {type:'error', message:`Use ${MAX_AGENT_NAME_LENGTH} characters or fewer.`} : undefined}
        onChange={value => { setDraft(value); setNotice('') }} />
      <Button type="submit" label="Save name" variant="secondary" width="100%" isDisabled={tooLong} />
      {notice && <p className="status" role="status">{notice}</p>}
    </VStack>
  </form>
}

function WakeSettings({voicePreference, onSave, name, sample}: {voicePreference: VoicePreference; onSave: PhoneShellProps['onSaveVoicePreference']; name: string; sample: PhoneShellProps['onVoiceSample']}) {
  const [wake,setWake] = useState(voicePreference.wake)
  const [pronounced,setPronounced] = useState(voicePreference.pronounced)
  const [speak,setSpeak] = useState(voicePreference.speak)
  const [testing,setTesting]=useState(false)
  const [audioStatus,setAudioStatus] = useState('')
  function update(nextWake: boolean, nextPronunciation: string, spoken = speak) {
    setWake(nextWake)
    onSave({wake:nextWake, pronounced:nextPronunciation.trim().slice(0,40), speak:spoken})
  }
  return <form onSubmit={event => {event.preventDefault();update(wake,pronounced)}}>
    <VStack gap={2}>
      <label><input type="checkbox" checked={wake} onChange={event => update(event.target.checked,pronounced)}/> Enable “Hey {name}” on glasses</label>
      {wake && <><TextInput label="Pronunciation (optional)" width="100%" value={pronounced} onChange={setPronounced}
        placeholder={name} description="If the name is hard to recognize, spell how it sounds using familiar English words."
        autoComplete="off" hasSpellCheck={false} />
        <Button type="submit" label="Save pronunciation" variant="secondary" />
        <p>Saying the wake phrase starts a conversation. A short audio buffer helps catch the first words of your question. Your private gateway receives audio only after activation.</p></>}
      <label><input type="checkbox" checked={speak} onChange={event => {
        setSpeak(event.target.checked)
        update(wake,pronounced,event.target.checked)
      }}/> Speak with GPT Realtime</label>
      {speak && <Button type="button" label="Test GPT voice" variant="secondary" isDisabled={testing} clickAction={async () => {
        setTesting(true)
        setAudioStatus('Preparing your GPT voice sample…')
        try {setAudioStatus(await sample()?'Sample playback finished.':'Audio unavailable. Check your output and gateway.')}
        catch {setAudioStatus('The voice sample could not play.')}
        finally {setTesting(false)}
      }} />}
      {audioStatus && <p role="status">{audioStatus}</p>}
      <p id="wake-status" role="status"></p>
    </VStack>
  </form>
}

function LockedVoiceSettings({receiver}:{receiver:NonNullable<NativeVoiceReceiver>}) {
  const [enabled,setEnabled]=useState(false)
  const [busy,setBusy]=useState(true)
  const [notice,setNotice]=useState('')
  useEffect(()=>{
    let active=true
    void receiver.status().then(value=>{if(active){setEnabled(value.enabled);setNotice(value.enabled?value.state:'')}})
      .catch(()=>{}).finally(()=>{if(active)setBusy(false)})
    return ()=>{active=false}
  },[receiver])
  return <section className="settings-section" aria-label="Locked-phone audio">
    <VStack gap={2}>
      <Button type="button" label={enabled?'Stop locked-phone audio':'Start locked-phone audio'} variant="secondary" isDisabled={busy}
        clickAction={async()=>{
          setBusy(true)
          try{
            const value=await receiver.set(!enabled)
            setEnabled(value.enabled);setNotice(value.enabled?'Listening for glasses replies. You can lock your iPhone.':'Stopped.')
          }catch(error){setNotice(error instanceof Error?error.message:'Could not connect to the audio gateway.')}
          finally{setBusy(false)}
        }}/>
      <Text>Send the glasses assistant’s spoken replies to this iPhone’s selected audio output.</Text>
      {notice && <p role="status">{notice}</p>}
    </VStack>
  </section>
}

function PhoneShell({onSearch, showGatewayAddress, onChooseSource, agentName, onSaveAgentName, voicePreference, onSaveVoicePreference, onVoiceSample, receiver, diagnosticLogs, onDiagnosticLogs}: PhoneShellProps) {
  const [appearance, setAppearance] = useState(savedAppearance)
  const [voiceName,setVoiceName] = useState(agentName)
  const [voiceSettings,setVoiceSettings] = useState(voicePreference)
  useEffect(() => {
    const renamed = (event: Event) => {
      const value = (event as CustomEvent<{name:string;voicePreference:VoicePreference}>).detail
      setVoiceName(value.name)
      setVoiceSettings(value.voicePreference)
    }
    window.addEventListener('wordperch-agent-renamed',renamed)
    return () => window.removeEventListener('wordperch-agent-renamed',renamed)
  },[])
  function changeAppearance(value: string) {
    const next = value === 'light' ? 'light' : 'dark'
    setAppearance(next)
    try { localStorage.setItem(appearanceKey, next) } catch { /* Keep the theme for this session. */ }
  }
  return <Theme theme={themes[defaultThemeSlug]} mode={appearance}>
  <main>
    <section id="shelf" aria-labelledby="library-title">
      <HStack as="header" className="masthead" hAlign="between" vAlign="center" gap={2}>
        <HStack as="p" className="brand" gap={1.5} vAlign="center"><img src="./flowread-icon.png" width="32" height="32" alt="" />Wordperch</HStack>
        <HStack gap={0} vAlign="center">
          <Button id="assistant-history" variant="ghost" label="Conversation history" isIconOnly icon={<Icon icon={ChatBubbleLeftIcon} />} />
          <Button id="library-notebook" variant="ghost" label="Notebook" isIconOnly icon={<Icon icon={BookOpenIcon} />} />
          <Button id="connection" variant="ghost" label="Settings" />
        </HStack>
      </HStack>
      <HStack className="shelf-heading" gap={2} hAlign="between" vAlign="end">
        <h1 id="library-title">Library</h1>
        <Button id="import" label="Import EPUB" size="md" />
        <input id="file" type="file" accept=".epub,application/epub+zip" hidden />
      </HStack>
      <section id="continue" aria-label="Continue reading" hidden></section>
      <VStack gap={2} className="shelf-toolbar">
        <nav id="shelf-scopes" aria-label="Library views">
          <Button variant="ghost" data-scope="all" aria-pressed="true" label="All books" />
          <Button variant="ghost" data-scope="recent" aria-pressed="false" label="Recent" />
          <Button variant="ghost" data-scope="downloaded" aria-pressed="false" label="Downloaded" />
        </nav>
        <LibrarySearch onSearch={onSearch} />
        <HStack className="shelf-controls" gap={1} vAlign="center">
          <output id="book-count" aria-live="polite"></output>
          <select id="shelf-sort" aria-label="Sort books">
            <option value="title">Title A–Z</option><option value="author">Author A–Z</option><option value="recent">Last opened</option>
          </select>
          <Button id="shelf-layout" variant="ghost" label="Covers"><Text id="shelf-layout-label">Covers</Text></Button>
        </HStack>
      </VStack>
      <p id="shelf-status" className="status" role="status"></p>
      <section id="books" className="books" aria-label="Books"></section>
      <footer className="library-footer">
        <Button id="refresh" variant="ghost" label="Refresh library" />
        <small className="build-version">{APP_VERSION}</small>
      </footer>
    </section>
    <section id="reader" hidden aria-labelledby="reader-title">
      <HStack id="reader-tools" as="header" className="reader-bar" gap={1} vAlign="center" hidden>
        <Button id="back" className="reader-icon" variant="ghost" label="Library" isIconOnly icon={<Icon icon={ArrowLeftIcon} />} />
        <VStack gap={0} className="reader-book"><Text id="reader-title" display="block">{null}</Text><Text id="reader-chapter" color="secondary" type="supporting" display="block">{null}</Text></VStack>
        <Button id="take-note" className="reader-icon" variant="ghost" label="Take note" isIconOnly icon={<Icon icon={PencilSquareIcon} />} />
        <Button id="reader-assistant" className="reader-icon" variant="ghost" label="Reading assistant" isIconOnly icon={<Icon icon={ChatBubbleLeftIcon} />} />
        <Button id="open-notebook" className="reader-icon" variant="ghost" label="Notebook" isIconOnly icon={<Icon icon={BookOpenIcon} />} />
        <Button id="toc" className="reader-icon" variant="ghost" label="Contents" isIconOnly icon={<Icon icon={ListBulletIcon} />} />
      </HStack>
      <article id="page" aria-label="Book text" tabIndex={0}></article>
      <footer className="reader-footer">
        <HStack id="playback-dock" className="playback-dock" gap={1} hAlign="between" vAlign="center" hidden>
          <Button id="pause" className="reader-icon" variant="ghost" label="Pause" isIconOnly icon={<Icon icon={PauseIcon} />} hidden />
          <VStack className="playback-word" gap={0}>
            <Text id="playing-word">{null}</Text><Text id="mirror-label" type="supporting" color="secondary">{null}</Text>
          </VStack>
          <Button id="end-mirror" variant="ghost" label="Read on iPhone" hidden />
        </HStack>
        <HStack id="reader-actions" className="reader-actions" gap={1} hAlign="center" vAlign="center" hidden>
          <Button id="previous-page" className="reader-icon" variant="ghost" label="Previous page" isIconOnly icon={<Icon icon="chevronLeft" />} />
          <Button id="type-size" className="reader-icon" variant="ghost" label="Aa" aria-label="Text size" />
          <Button id="play" className="word-mode" label="Word mode" variant="primary" icon={<Icon icon={PlayIcon} />} />
          <Button id="playback-settings" className="reader-icon" label="Reading speed and progress" variant="ghost" isIconOnly icon={<Icon icon={AdjustmentsHorizontalIcon} />} />
          <Button id="next-page" className="reader-icon" variant="ghost" label="Next page" isIconOnly icon={<Icon icon="chevronRight" />} />
        </HStack>
        <p className="status" id="reader-status" role="status"></p>
        <Button id="reader-toggle" variant="ghost" label="Show reading controls" aria-controls="reader-tools reader-actions" aria-expanded="false">
          <Text id="page-position" type="supporting" color="secondary">{null}</Text>
        </Button>
      </footer>
    </section>
    <dialog className="reader-sheet" id="reader-appearance" aria-labelledby="reader-appearance-title">
      <header><h2 id="reader-appearance-title">Text size</h2><Button id="close-reader-appearance" variant="ghost" label="Close" isIconOnly icon={<Icon icon="close" />} /></header>
      <HStack className="reader-setting-row" gap={2} hAlign="between" vAlign="center">
        <Button id="font-smaller" size="lg" variant="secondary" label="A−" aria-label="Smaller text" />
        <output id="font-value" aria-live="polite"></output>
        <Button id="font-larger" size="lg" variant="secondary" label="A+" aria-label="Larger text" />
      </HStack>
    </dialog>
    <dialog className="reader-sheet" id="reader-playback" aria-labelledby="reader-playback-title">
      <header><h2 id="reader-playback-title">Word mode</h2><Button id="close-reader-playback" variant="ghost" label="Close" isIconOnly icon={<Icon icon="close" />} /></header>
      <VStack className="reader-setting-row" gap={2}>
        <Text as="p" weight="semibold">Reading speed</Text>
        <HStack className="pace" gap={1} hAlign="between" vAlign="center">
          <Button id="slower" className="reader-icon" variant="secondary" label="−" aria-label="Slower" />
          <HStack gap={1} vAlign="center"><input id="wpm" type="number" min="100" step="1" aria-label="Words per minute" /><Text type="supporting">WPM</Text></HStack>
          <Button id="faster" className="reader-icon" variant="secondary" label="+" aria-label="Faster" />
        </HStack>
        <label><input id="stop-at-chapter" type="checkbox" defaultChecked /> Pause at chapter end</label>
        <p className="status" id="glasses-speed-note" role="status"></p>
        <HStack className="sentence-actions" gap={1} hAlign="between">
          <Button id="rewind" variant="ghost" label="Previous sentence" /><Button id="advance" variant="ghost" label="Next sentence" />
        </HStack>
      </VStack>
      <VStack className="reader-setting-row" gap={1}>
        <Text as="p" weight="semibold">Reading progress</Text>
        <Text id="chapter-progress" as="p" color="secondary">{null}</Text><Text id="book-progress" as="p" color="secondary">{null}</Text>
      </VStack>
    </dialog>
    <dialog id="setup" aria-labelledby="settings-title">
      <header><h2 id="settings-title">Settings</h2><Button id="close-setup" variant="ghost" label="Close" /></header>
      <section className="settings-section" aria-labelledby="appearance-label">
        <h3 id="appearance-label">Appearance</h3>
        <SegmentedControl value={appearance} onChange={changeAppearance} label="Appearance" size="lg" layout="fill">
          <SegmentedControlItem value="dark" label="Dark" />
          <SegmentedControlItem value="light" label="Light" />
        </SegmentedControl>
      </section>
      <AgentNameSettings agentName={voiceName} onSave={onSaveAgentName} />
      <WakeSettings key={voiceName} voicePreference={voiceSettings} sample={onVoiceSample}
        onSave={value => {setVoiceSettings(value); onSaveVoicePreference(value)}} name={voiceName} />
      <Button id="assistant-ai-settings" label="AI model and quiz difficulty" variant="secondary" width="100%" />
      {receiver && <LockedVoiceSettings receiver={receiver}/>}
      <section className="settings-section" aria-labelledby="diagnostics-label">
        <h3 id="diagnostics-label">Beta diagnostics</h3>
        <label><input type="checkbox" defaultChecked={diagnosticLogs} onChange={event => onDiagnosticLogs(event.target.checked)} /> Send diagnostics to my gateway</label>
        <p>Records connection, control, and display events for troubleshooting. The gateway retains them for up to three days.</p>
      </section>
      <section className="settings-section" aria-labelledby="source-label">
        <h3 id="source-label">Library source</h3>
        <Button id="change-library-source" variant="secondary" label="Choose library source" width="100%" />
      </section>
      <form id="connection-form" className="settings-section">
        <h3>Library connection</h3>
        {showGatewayAddress && <label>Wordperch gateway URL<input id="server" type="url" required
          placeholder="https://books.example.org/wordperch" autoComplete="url" /></label>}
        <label>Gateway access key (optional)<input id="gateway-access-key" type="password" autoComplete="off"
          autoCapitalize="off" spellCheck={false} aria-describedby="gateway-key-hint" /></label>
        <p id="gateway-key-hint" className="status">Wordperch saves the key on this device. Leave it blank if you sign in through Tailscale.</p>
        <p id="setup-status" className="status" role="status"></p>
        <Button type="submit" variant="primary" size="lg" width="100%" label="Connect" />
      </form>
    </dialog>
    <dialog className="reader-sheet" id="chapters" aria-labelledby="chapters-title"><header><h2 id="chapters-title">Contents</h2><Button id="close-chapters" variant="ghost" label="Close" isIconOnly icon={<Icon icon="close" />} /></header><section id="chapter-list" aria-label="Chapter list"></section></dialog>
    <dialog className="reader-sheet notebook-sheet" id="notebook-sheet" aria-label="Reading notebook"><section id="notebook-content"></section></dialog>
    <dialog className="reader-sheet notebook-sheet" id="assistant-sheet" aria-label="Reading assistant"><section></section></dialog>
    <LibraryOnboarding onChoose={onChooseSource} />
  </main>
  </Theme>
}

export function renderPhoneShell(container: Element, props: PhoneShellProps) {
  flushSync(() => createRoot(container).render(<PhoneShell {...props} />))
}
