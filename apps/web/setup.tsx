import '@astryxdesign/core/reset.css'
import '@astryxdesign/core/astryx.css'
import { useEffect, useState, type FormEvent } from 'react'
import { createRoot } from 'react-dom/client'
import { Button } from '@astryxdesign/core/Button'
import { Layout, LayoutContent, LayoutHeader, Section, VStack } from '@astryxdesign/core/Layout'
import { Heading, Text } from '@astryxdesign/core/Text'
import { TextInput } from '@astryxdesign/core/TextInput'
import { TopNav } from '@astryxdesign/core/TopNav'
import { Theme } from '@astryxdesign/core/theme'
import { themes } from '../../src/astryx-themes'
import { ReaderShelf } from './shelf'
import { ConfigureLibrary } from './configure-library'
import { InviteReader } from './invite-reader'
import { ReplaceLibrary } from './replace-library'
import { DisplayPairing } from './display-pairing'
import { ProviderGrants } from './provider-grants'
import { cachedReaderLease } from './offline'
import type { components } from './setup.generated'

type SetupState = components['schemas']['SetupStatus']['state'] | 'checking' | 'unreachable'
type Owner = components['schemas']['Owner']
const api = new URL('../api/v2/', location.href)
const setupCommand = 'docker compose exec wordperch wordperch admin claim'
const recoveryCommand = 'docker compose exec wordperch wordperch admin recover'
const messages: Record<number, string> = {
  401: 'The code is invalid or expired. Issue a new code on the server.',
  403: 'Use the configured private server address, or open the setup page on the server host.',
  409: 'An owner has already claimed this server. Use the recovery command on the server.',
  429: 'There were too many attempts. Issue a new code on the server.',
}

function SetupPage() {
  const [state, setState] = useState<SetupState>('checking')
  const [owner, setOwner] = useState<Owner>()
  const [library, setLibrary] = useState(false)
  const [connectedVersion, setConnectedVersion] = useState('')
  const [generation, setGeneration] = useState(0)
  const [offline, setOffline] = useState(false)
  const [showRecovery, setShowRecovery] = useState(false)
  const [name, setName] = useState('')
  const [code, setCode] = useState('')
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)

  async function refresh() {
    setState('checking')
    setOffline(false)
    try {
      const status = await fetch(new URL('setup/status', api), {cache: 'no-store', signal: AbortSignal.timeout(3000)})
      if (!status.ok) throw new Error()
      const setup: components['schemas']['SetupStatus'] = await status.json()
      setState(setup.state)
      if (setup.state === 'owner_exists') {
        const session = await fetch(new URL('me', api), {cache: 'no-store'})
        if (session.ok) {
          const profile: Owner | components['schemas']['Reader'] = await session.json()
          if (profile.role === 'instance_administrator') setOwner(profile)
        }
        const capabilities = await fetch(new URL('capabilities', api))
        if (capabilities.ok) setLibrary((await capabilities.json() as components['schemas']['Features']).libraryConfigured)
      }
    } catch {
      setState('unreachable')
      if (await cachedReaderLease(api).catch(() => undefined)) { setLibrary(true); setOffline(true) }
    }
  }

  useEffect(() => { void refresh() }, [])

  async function claim(event: FormEvent) {
    event.preventDefault()
    if (busy) return
    setBusy(true)
    setError('')
    try {
      const request: components['schemas']['ClaimRequest'] = { name: name.trim(), code: code.trim() }
      const result = await fetch(new URL('setup/claim', api), {
        method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify(request),
      })
      if (result.ok) {
        setCode('')
        await refresh()
      } else {
        setError(messages[result.status] ?? 'The server could not accept the claim. Check the name and code and try again.')
        if (result.status === 409) await refresh()
      }
    } catch {
      setError('Cannot reach the server. Check the connection and try again.')
    } finally {
      setBusy(false)
    }
  }

  const recovering = state === 'owner_exists'
  const showSetupCard = Boolean(owner) || state !== 'owner_exists' || !library || showRecovery
  return <Layout height="auto" contentWidth={1080} defaultHasDividers
    header={<LayoutHeader>
      <TopNav label="WordPerch"
        heading={<Heading level={1}>WordPerch</Heading>}
        endContent={!owner && recovering && library
          ? <Button variant="ghost" label="Owner recovery" onClick={() => setShowRecovery(value => !value)} />
          : owner ? <Text type="supporting" color="secondary">Owner · {owner.name}</Text> : null} />
    </LayoutHeader>}
    content={<LayoutContent><VStack gap={5} paddingBlock={4}>
      {showSetupCard && <Section><VStack gap={3}>
        <Text type="label" color="accent">{owner ? 'Instance administration' : 'Private server setup'}</Text>
        <Heading level={2} type="display-1">{owner ? 'Server claimed' : 'Set up your server'}</Heading>
        {state === 'checking' && <Text role="status" color="secondary">Checking setup status…</Text>}
        {state === 'unreachable' && !offline && <VStack gap={2}>
          <Text role="status">Cannot reach this server. Check its address and try again.</Text>
          <Button label="Try again" onClick={() => void refresh()} />
        </VStack>}
        {owner && <Text role="status" color="secondary">Signed in as {owner.name}, the instance owner.</Text>}
        {!owner && (state === 'claim_required' || recovering && (!library || showRecovery)) && <>
          <Text color="secondary">{recovering ? 'Issue a recovery code from the server host to restore owner access.' :
            'Issue a one-time code from the server host to establish the instance owner.'}</Text>
          <Text as="p"><code>{recovering ? recoveryCommand : setupCommand}</code></Text>
          <form onSubmit={event => void claim(event)}>
            <VStack gap={3}>
              <TextInput label={recovering ? 'Owner name' : 'Your name'} value={name}
                onChange={setName} autoComplete="name" isRequired />
              <TextInput label={recovering ? 'Recovery code' : 'Claim code'} type="password" value={code}
                onChange={setCode} isRequired autoComplete="off" />
              {error && <Text role="alert">{error}</Text>}
              <Button label={recovering ? 'Recover owner access' : 'Claim server'}
                type="submit" isDisabled={busy || !name.trim() || code.trim().length !== 43} />
            </VStack>
          </form>
        </>}
      </VStack></Section>}
      {owner && !library && <ConfigureLibrary api={api} onConnected={version => {
        setLibrary(true)
        setConnectedVersion(version)
      }} />}
      {connectedVersion && <Text role="status">Connected to Kavita {connectedVersion}.</Text>}
      {owner && library && <InviteReader api={api} />}
      {owner && library && <ProviderGrants key={generation} api={api} />}
      {owner && library && <ReplaceLibrary api={api} onReplaced={value => {
        setConnectedVersion('')
        setGeneration(value)
      }} />}
      {generation > 0 && <Text role="status">Kavita generation {generation} is active.</Text>}
      {library && <ReaderShelf key={generation} api={api} offline={offline} reconnect={() => void refresh()} />}
    </VStack></LayoutContent>} />
}

const displayMode = new URL(location.href).searchParams.get('display') === '1'

createRoot(document.getElementById('server-app')!).render(
  <Theme theme={themes.wordperch} mode="dark">{displayMode ? <DisplayPairing api={api} /> : <SetupPage />}</Theme>,
)

if ('serviceWorker' in navigator) void navigator.serviceWorker.register('./sw.js').catch(() => {})
