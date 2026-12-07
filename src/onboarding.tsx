import { useState } from 'react'
import { Button } from '@astryxdesign/core/Button'
import { RadioList, RadioListItem } from '@astryxdesign/core/RadioList'
import { HStack, VStack } from '@astryxdesign/core/Stack'
import { Text } from '@astryxdesign/core/Text'
import { strToU8, zipSync } from 'fflate'
import skill from '../.agents/skills/wordperch-tailnet-setup/SKILL.md?raw'
import hostGuide from '../.agents/skills/wordperch-tailnet-setup/references/host.md?raw'
import sharedGuide from '../.agents/skills/wordperch-tailnet-setup/references/shared-hostname.md?raw'
import setupScript from '../.agents/skills/wordperch-tailnet-setup/scripts/setup.py?raw'

export type LibrarySource = 'files' | 'kavita' | 'calibre'
type ServerSource = Exclude<LibrarySource, 'files'>
export const LIBRARY_SOURCE = 'wordperch.library-source.v1'

const serverNames = {kavita: 'Kavita', calibre: 'calibre Content server'}
const skillName = 'wordperch-tailnet-setup'

function downloadSkill(source: ServerSource) {
  const sourceNote = `\n\nSet up Wordperch for the reader’s ${serverNames[source]}. Use the ${source} source instructions in this skill.\n`
  const files = {
    'SKILL.md': skill.replace('# Set up Wordperch on a personal tailnet', '# Set up Wordperch on a personal tailnet' + sourceNote),
    'references/host.md': hostGuide,
    'references/shared-hostname.md': sharedGuide,
    'scripts/setup.py': setupScript,
  }
  const bytes = zipSync(Object.fromEntries(Object.entries(files).map(([name, content]) => [`${skillName}/${name}`, strToU8(content)])))
  const handle = URL.createObjectURL(new Blob([bytes], {type: 'application/zip'}))
  const link = document.createElement('a')
  link.href = handle
  link.download = `wordperch-${source}-setup-skill.zip`
  link.click()
  window.setTimeout(() => URL.revokeObjectURL(handle), 30000)
}

function setupPrompt(source: ServerSource) {
  return `Use the Wordperch Tailnet Setup agent skill to connect my ${serverNames[source]} to Wordperch. Install the attached ${skillName} folder or read it from https://github.com/StevenBuglione/wordperch/tree/main/.agents/skills/${skillName}. Guide me through my gateway, private Tailscale connection, and iPhone certificate trust, then verify that the catalog opens in Wordperch.`
}

export function LibraryOnboarding({onChoose}: {onChoose: (source?: LibrarySource) => void}) {
  const [source, setSource] = useState<LibrarySource | ''>('')
  const [guide, setGuide] = useState<ServerSource | null>(null)
  const [copyStatus, setCopyStatus] = useState('')
  const [showPrompt, setShowPrompt] = useState(false)

  function finish(value?: LibrarySource) {
    setGuide(null)
    setCopyStatus('')
    setShowPrompt(false)
    document.querySelector<HTMLDialogElement>('#library-onboarding')?.close()
    onChoose(value)
  }

  async function copyPrompt(value: ServerSource) {
    try {
      await navigator.clipboard.writeText(setupPrompt(value))
      setCopyStatus('Setup prompt copied.')
    } catch {
      setShowPrompt(true)
      setCopyStatus('Select and copy the prompt below.')
    }
  }

  return <dialog id="library-onboarding" className="onboarding" aria-labelledby="onboarding-title" onCancel={event => { event.preventDefault(); finish() }}>
    <img className="onboarding-art" src="./wordperch-welcome.webp" alt="" width="1000" height="625" decoding="async" />
    <VStack gap={3} className="onboarding-content">
      <HStack hAlign="between" vAlign="center" gap={2}>
        <Text type="label" color="accent">Wordperch</Text>
        <Button label="Close" variant="ghost" onClick={() => finish()} />
      </HStack>
      <VStack gap={1}>
        <h2 id="onboarding-title">{guide ? `Connect ${serverNames[guide]}` : 'Where are your books?'}</h2>
        <Text as="p" color="secondary">{guide
          ? 'Give the setup skill to your coding agent. It walks through your private gateway and checks that Wordperch can reach your books.'
          : 'Choose how you want to start your library.'}</Text>
      </VStack>
      {guide ? <VStack gap={2}>
        <Button label="Download agent skill" variant="secondary" onClick={() => downloadSkill(guide)} />
        <Button label="Copy setup prompt" variant="secondary" onClick={() => void copyPrompt(guide)} />
        {copyStatus && <p className="status" role="status">{copyStatus}</p>}
        {showPrompt && <textarea aria-label="Setup prompt" readOnly value={setupPrompt(guide)} rows={5} onFocus={event => event.target.select()} />}
        <HStack hAlign="between" gap={2}>
          <Button label="Back" variant="ghost" onClick={() => { setGuide(null); setCopyStatus(''); setShowPrompt(false) }} />
          <Button label="Connect library" variant="primary" onClick={() => finish(guide)} />
        </HStack>
      </VStack> : <VStack gap={3}>
        <RadioList label="Library source" isLabelHidden value={source} onChange={value => setSource(value as LibrarySource)} width="100%">
          <RadioListItem label="EPUB files" value="files" description="Import books from Files and read offline." />
          <RadioListItem label="Kavita" value="kavita" description="Browse and download from your Kavita library." />
          <RadioListItem label="calibre Content server" value="calibre" description="Browse and download from your calibre library." />
        </RadioList>
        <Button label="Continue" variant="primary" isDisabled={!source} width="100%" onClick={() => {
          if (source === 'files') finish(source)
          else if (source) setGuide(source)
        }} />
      </VStack>}
    </VStack>
  </dialog>
}
