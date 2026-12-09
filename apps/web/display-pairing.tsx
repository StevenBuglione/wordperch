import { useEffect, useMemo, useRef, useState, type FormEvent } from 'react'
import { Button } from '@astryxdesign/core/Button'
import { Divider } from '@astryxdesign/core/Divider'
import { Card, HStack, Layout, LayoutContent, LayoutHeader, VStack } from '@astryxdesign/core/Layout'
import { Spinner } from '@astryxdesign/core/Spinner'
import { StatusDot } from '@astryxdesign/core/StatusDot'
import { Heading, Text } from '@astryxdesign/core/Text'
import { TextInput } from '@astryxdesign/core/TextInput'
import { TopNav } from '@astryxdesign/core/TopNav'
import { focusParts } from '../../src/focus'
import { qrSvgDataUri } from './qr-svg'
import { SharedPlaybackPanel, useSharedPlayback } from './shared-playback'
import { TvCinema } from './tv-cinema'
import type { components } from './setup.generated'

type Pairing = components['schemas']['DisplayCode']
type Candidate = components['schemas']['DisplayCandidate']
type Device = components['schemas']['DisplayDevice']
type Reading = components['schemas']['DisplayReading']
type Revision = components['schemas']['DisplayRevision']

const PAIRING_CODE_PATTERN = /^[23456789BCDFGHJKMNPQRSTVWXYZ]{8}$/

export function readPairingQuery(search = window.location.search): string {
  const raw = new URLSearchParams(search).get('pair')
  if (!raw) return ''
  const normalized = raw.trim().toUpperCase().replace(/\s/g, '')
  return PAIRING_CODE_PATTERN.test(normalized) ? normalized : ''
}

function clearPairingQuery() {
  const url = new URL(window.location.href)
  if (!url.searchParams.has('pair')) return
  url.searchParams.delete('pair')
  window.history.replaceState(null, '', url.pathname + url.search + url.hash)
}

function send(api: URL, route: string, body: unknown, signal?: AbortSignal) {
  return fetch(new URL(route, api), {
    method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify(body), signal,
  })
}

export function DisplayPairing({ api }: { api: URL }) {
  const [pairing, setPairing] = useState<Pairing>()
  const [device, setDevice] = useState<Device>()
  const [reading, setReading] = useState<Reading>()
  const [checking, setChecking] = useState(true)
  const [blocked, setBlocked] = useState(false)
  const [autoStart, setAutoStart] = useState(true)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const shared = useSharedPlayback(new URL('display/session', api).href, 'tv', Boolean(device))
  const startButton = useRef<HTMLButtonElement>(null)
  useEffect(() => {
    if (!checking && !device && !pairing && !autoStart) startButton.current?.focus()
  }, [autoStart, checking, device, pairing])
  const approvalUrl = new URL('../../reader/', api)
  const pairUrlHref = useMemo(() => {
    if (!pairing) return ''
    const url = new URL('../../reader/', api)
    url.searchParams.set('pair', pairing.code)
    return url.href
  }, [api, pairing])
  const qrUri = useMemo(() => {
    if (!pairUrlHref) return ''
    try {
      return qrSvgDataUri(pairUrlHref)
    } catch {
      return ''
    }
  }, [pairUrlHref])

  useEffect(() => {
    const abort = new AbortController()
    async function restore() {
      const result = await fetch(new URL('capabilities?displayMajor=2', api), {signal: abort.signal})
      if (result.status === 426) {
        setBlocked(true)
        setError('This TV display requires a compatible WordPerch server. Update WordPerch and reconnect.')
        return
      }
      if (!result.ok) throw new Error()
      const capability: components['schemas']['Features'] = await result.json()
      if (capability.apiMajor !== 2 || (capability.displayMajor !== undefined && capability.displayMajor !== 2)) {
        setBlocked(true)
        setError('This TV display requires a compatible WordPerch server. Update WordPerch and reconnect.')
        return
      }
      if (!capability.libraryConfigured) {
        setBlocked(true)
        setError('Connect a library in WordPerch setup before pairing this display.')
        return
      }
      const response = await fetch(new URL('display', api), {signal: abort.signal})
      if (response.ok) setDevice(await response.json() as Device)
      else if (response.status !== 401) throw new Error()
    }
    void restore().catch(() => {
      if (!abort.signal.aborted) {
        setAutoStart(false)
        setError('Could not reach WordPerch. Try again.')
      }
    }).finally(() => { if (!abort.signal.aborted) setChecking(false) })
    return () => abort.abort()
  }, [api])

  useEffect(() => {
    if (checking || device || pairing || blocked || error || !autoStart) return
    const abort = new AbortController()
    setBusy(true)
    void send(api, 'pairings', {name: 'WordPerch TV', apiMajor: 2}, abort.signal)
      .then(async response => {
        if (!response.ok) throw new Error()
        const created = await response.json() as Pairing
        if (!abort.signal.aborted) setPairing(created)
      })
      .catch(() => {
        if (!abort.signal.aborted) {
          setAutoStart(false)
          setError('Could not start pairing. Check your connection and try again.')
        }
      })
      .finally(() => {
        if (!abort.signal.aborted) setBusy(false)
      })
    return () => abort.abort()
  }, [api, autoStart, blocked, checking, device, error, pairing])

  useEffect(() => {
    if (!pairing) return
    const abort = new AbortController()
    let interval: number
    const poll = async () => {
      try {
        const response = await send(api, `pairings/${pairing.id}/exchange`, {proof: pairing.proof}, abort.signal)
        if (response.ok) {
          const nativeDisplay = (window as Window & {WordPerchDisplay?: {storePairing: () => void}}).WordPerchDisplay
          nativeDisplay?.storePairing()
          setDevice(await response.json() as Device)
          setPairing(undefined)
          setAutoStart(false)
          return
        }
        if (response.status === 404) {
          setAutoStart(false)
          setPairing(undefined)
          setError('The pairing code has expired. Start again for a new code.')
          return
        }
      } catch {
        if (abort.signal.aborted) return
      }
      if (!abort.signal.aborted) interval = window.setTimeout(() => void poll(), 2000)
    }
    interval = window.setTimeout(() => void poll(), 1500)
    return () => { window.clearTimeout(interval); abort.abort() }
  }, [api, pairing])

  useEffect(() => {
    if (!device) return
    const abort = new AbortController()
    let timer: number
    const update = async () => {
      try {
        const status = await fetch(new URL('display', api), {signal: abort.signal})
        if (status.status === 401) {
          setAutoStart(false)
          setDevice(undefined)
          setReading(undefined)
          setError('This display was disconnected. Pair again to continue.')
          return
        }
        if (!status.ok) throw new Error()
        const reading = await fetch(new URL('display/reading', api), {signal: abort.signal})
        setReading(reading.status === 200 ? await reading.json() as Reading : undefined)
      } catch {
        if (!abort.signal.aborted) setReading(undefined)
      }
      if (!abort.signal.aborted) timer = window.setTimeout(() => void update(), 3000)
    }
    void update()
    return () => { window.clearTimeout(timer); abort.abort() }
  }, [api, device])

  async function start() {
    setBusy(true)
    setError('')
    try {
      const response = await send(api, 'pairings', {name: 'WordPerch TV', apiMajor: 2}, AbortSignal.timeout(5000))
      if (!response.ok) throw new Error()
      setPairing(await response.json() as Pairing)
    } catch {
      setAutoStart(false)
      setError('Could not start pairing. Check your connection and try again.')
    } finally {
      setBusy(false)
    }
  }

  async function disconnect() {
    try {
      const response = await fetch(new URL('display', api), {method: 'DELETE', signal: AbortSignal.timeout(5000)})
      if (!response.ok) throw new Error()
      setAutoStart(false)
      setDevice(undefined)
      setReading(undefined)
    } catch {
      setError('Could not disconnect this display. Try again.')
    }
  }

  const [before, focus, after] = focusParts(reading?.word ?? '')
  if (!checking && device && !shared.snapshot && !reading) {
    return <TvCinema api={api} deviceName={device.name} statusMessage={shared.message} onDisconnect={() => void disconnect()} />
  }
  const navStatus = checking
    ? <HStack gap={2} vAlign="center"><Spinner size="sm" /><Text type="supporting" color="secondary">Connecting…</Text></HStack>
    : device && shared.snapshot
      ? <HStack gap={2} vAlign="center">
          <StatusDot variant={shared.snapshot.playing ? 'success' : 'accent'} isPulsing={shared.snapshot.playing} label="Live session" />
          <Text type="supporting" color="secondary">{device.name}</Text>
        </HStack>
      : device
        ? <HStack gap={2} vAlign="center">
            <StatusDot variant="success" isPulsing label="Connected" />
            <Text type="supporting" color="secondary">{device.name}</Text>
          </HStack>
        : pairing
          ? <HStack gap={2} vAlign="center">
              <StatusDot variant="accent" isPulsing label="Ready to pair" />
              <Text type="supporting" color="secondary">Waiting for phone</Text>
            </HStack>
          : null

  return <Layout height="fill" contentWidth={1280}
    header={<LayoutHeader>
      <TopNav label="WordPerch TV" heading={<Heading level={1}>WordPerch TV</Heading>} endContent={navStatus} />
    </LayoutHeader>}
    content={<LayoutContent><VStack gap={4} padding={4} minHeight="78vh" vAlign="center">
      {error && <Card variant="muted" padding={3}><Text role="alert">{error}</Text></Card>}
      {checking ? <VStack gap={3} hAlign="center" vAlign="center" padding={6}>
        <Spinner size="lg" />
        <Text role="status" type="large" color="secondary">Connecting…</Text>
      </VStack> : device ? (shared.snapshot ? <VStack gap={3}>
        <SharedPlaybackPanel playback={shared} actor="tv" />
        <HStack hAlign="end">
          <Button label="Disconnect display" variant="ghost" onClick={() => void disconnect()} />
        </HStack>
      </VStack> : reading ? <VStack gap={4} minHeight="68vh" vAlign="between">
        <VStack gap={0.5}>
          <Text type="label" color="accent">Now reading</Text>
          <Heading level={2} type="display-1">{reading.title}</Heading>
        </VStack>
        <VStack gap={4} paddingBlock={4}>
          <Divider variant="subtle" />
          <Text as="p" type="display-2" display="block" justify="center" data-display-word>
            {before}<Text as="span" type="inherit" color="accent"><strong>{focus}</strong></Text>{after}
          </Text>
          <Divider variant="subtle" />
        </VStack>
        <HStack hAlign="between" vAlign="center" wrap="wrap" gap={3}>
          <Text type="supporting" color="secondary">{device.name}</Text>
          <Button label="Disconnect display" variant="secondary" onClick={() => void disconnect()} />
        </HStack>
      </VStack> : <VStack gap={4} maxWidth={780}>
        <HStack gap={2} vAlign="center">
          <StatusDot variant="success" isPulsing label="Connected" />
          <Text type="label" color="accent">Connected to your library</Text>
        </HStack>
        <Heading level={2} type="display-1">Display connected</Heading>
        <Text type="large" color="secondary">
          Open any book on your phone or browser and choose Read together on WordPerch TV to begin a cinema reading session.
        </Text>
        <Divider variant="subtle" />
        <HStack gap={6} wrap="wrap">
          <VStack gap={0.5}>
            <Text type="label" color="secondary">Display</Text>
            <Text type="large">{device.name}</Text>
          </VStack>
          <VStack gap={0.5}>
            <Text type="label" color="secondary">Controls</Text>
            <Text type="large">Remote D-pad &amp; Phone</Text>
          </VStack>
          <VStack gap={0.5}>
            <Text type="label" color="secondary">Connection</Text>
            <Text type="large">Private Tailnet</Text>
          </VStack>
        </HStack>
        {shared.message && <Text role="status" color="secondary">{shared.message}</Text>}
        <HStack gap={3}>
          <Button label="Disconnect display" variant="secondary" onClick={() => void disconnect()} />
        </HStack>
      </VStack>) : pairing ? <HStack gap={6} vAlign="center" hAlign="between" wrap="nowrap">
        <VStack gap={3} maxWidth={480}>
          <Text type="label" color="accent">Private display setup</Text>
          <Heading level={2} type="display-1">Scan to pair this TV</Heading>
          <Text type="large" color="secondary">
            Point your phone camera at the QR code to connect this TV to your WordPerch library in one tap.
          </Text>
          <Divider variant="subtle" />
          <VStack gap={0.5}>
            <Text type="label" color="secondary">Or open {approvalUrl.href} and enter code</Text>
            <Text type="display-3" data-pairing-code>{pairing.code}</Text>
          </VStack>
          <HStack gap={3} wrap="wrap">
            <Button label="Get new code" variant="secondary" isDisabled={busy} onClick={() => void start()} />
            <Button label="Cancel" variant="ghost" onClick={() => { setAutoStart(false); setPairing(undefined) }} />
          </HStack>
        </VStack>
        <Card variant="default" elevation="high" padding={4}>
          <VStack gap={2} hAlign="center">
            {qrUri && <img src={qrUri} alt="Scan with your phone camera to pair WordPerch TV"
              width={260} height={260} data-pair-url={pairUrlHref} />}
            <Text type="label" color="secondary">Scan with phone camera</Text>
          </VStack>
        </Card>
      </HStack> : blocked ? <VStack gap={4} maxWidth={680}>
        <Text type="label" color="accent">Display setup</Text>
        <HStack gap={3}><Button variant="primary" label="Check again" onClick={() => window.location.reload()} /></HStack>
      </VStack> : busy && autoStart ? <VStack gap={3} hAlign="center" vAlign="center" padding={6}>
        <Spinner size="lg" />
        <Text role="status" type="large" color="secondary">Preparing pairing code…</Text>
      </VStack> : <VStack gap={4} maxWidth={680}>
        <Text type="label" color="accent">Private display setup</Text>
        <Heading level={2} type="display-1">Pair this TV</Heading>
        <Text type="large" color="secondary">Start pairing to display a private QR code for your phone.</Text>
        <HStack gap={3}>
          <Button variant="primary" label="Start pairing" onClick={() => void start()} isDisabled={busy} ref={startButton} />
        </HStack>
      </VStack>}
    </VStack></LayoutContent>} />
}

export function ManageDisplays({ api }: { api: URL }) {
  const initialQueryCode = useMemo(() => readPairingQuery(), [])
  const [open, setOpen] = useState(Boolean(initialQueryCode))
  const [code, setCode] = useState(initialQueryCode)
  const [candidate, setCandidate] = useState<Candidate>()
  const [devices, setDevices] = useState<Device[]>([])
  const [message, setMessage] = useState('')
  const [busy, setBusy] = useState(false)
  const approveButton = useRef<HTMLButtonElement>(null)

  async function refresh(signal?: AbortSignal) {
    const response = await fetch(new URL('devices', api), {signal})
    if (!response.ok) throw new Error()
    setDevices(await response.json() as Device[])
  }

  useEffect(() => {
    if (!open) return
    const abort = new AbortController()
    void refresh(abort.signal).catch(() => {
      if (!abort.signal.aborted) setMessage('Could not load your displays.')
    })
    return () => abort.abort()
  }, [open, api])

  useEffect(() => {
    if (!initialQueryCode) return
    const abort = new AbortController()
    setBusy(true)
    setMessage('')
    void send(api, 'pairings/review', {code: initialQueryCode}, abort.signal)
      .then(async response => {
        if (abort.signal.aborted) return
        if (!response.ok) {
          setCandidate(undefined)
          clearPairingQuery()
          setMessage(response.status === 404
            ? 'That code is expired or already used. Get a new code from the TV.'
            : 'Could not approve this display. Try again.')
          return
        }
        setCandidate(await response.json() as Candidate)
      })
      .catch(() => {
        if (!abort.signal.aborted) setMessage('Could not reach WordPerch.')
      })
      .finally(() => {
        if (!abort.signal.aborted) setBusy(false)
      })
    return () => abort.abort()
  }, [api, initialQueryCode])

  useEffect(() => {
    if (candidate) approveButton.current?.focus()
  }, [candidate])

  async function submit(event: FormEvent) {
    event.preventDefault()
    if (busy) return
    setBusy(true)
    setMessage('')
    try {
      const response = await send(api, candidate ? `pairings/${candidate.id}/approve` : 'pairings/review', {code})
      if (!response.ok) {
        setCandidate(undefined)
        clearPairingQuery()
        setMessage(response.status === 404 ? 'That code is expired or already used. Get a new code from the TV.'
          : 'Could not approve this display. Try again.')
      } else if (candidate) {
        clearPairingQuery()
        setMessage(`${candidate.name} approved. The TV will connect shortly.`)
        setCandidate(undefined)
        setCode('')
        void refresh().catch(() => {})
      } else {
        setCandidate(await response.json() as Candidate)
      }
    } catch {
      setMessage('Could not reach WordPerch.')
    } finally {
      setBusy(false)
    }
  }

  async function revoke(device: Device) {
    try {
      const response = await fetch(new URL(`devices/${device.id}`, api), {method: 'DELETE'})
      if (!response.ok) throw new Error()
      await refresh()
    } catch {
      setMessage('Could not revoke this display.')
    }
  }

  return <VStack gap={2}>
    <Button label={open ? 'Close display settings' : 'Pair a display'} variant="ghost" onClick={() => setOpen(!open)} />
    {open && <>
      <form onSubmit={event => void submit(event)}><VStack gap={2}>
        {candidate ? <Text>Allow {candidate.name} to connect as a display?</Text> :
          <TextInput label="Code from the TV" value={code} onChange={value => setCode(value.toUpperCase().replace(/\s/g, '').slice(0, 8))}
            autoComplete="off" isRequired />}
        <Button type="submit" variant="primary" label={candidate ? 'Approve display' : 'Review code'} isDisabled={busy || code.length !== 8}
          ref={candidate ? approveButton : undefined} />
        {candidate && <Button type="button" label="Use a different code" variant="ghost" onClick={() => {
          clearPairingQuery()
          setCandidate(undefined)
          setCode('')
        }} />}
      </VStack></form>
      {message && <Text role="status">{message}</Text>}
      <Button label="Refresh paired displays" variant="ghost" onClick={() => void refresh().catch(() => setMessage('Could not load your displays.'))} />
      {devices.map(device => <Button key={device.id} label={`Revoke ${device.name}`} variant="secondary"
        onClick={() => void revoke(device)} />)}
    </>}
  </VStack>
}


export function ShowOnDisplay({ api, edition, currentPosition, onShared }: {
  api: URL
  edition: string
  currentPosition: () => {href: string; offset: number} | undefined
  onShared: (deviceId: string) => void
}) {
  const [devices, setDevices] = useState<Device[]>()
  const [message, setMessage] = useState('')
  const [working, setWorking] = useState(false)
  const [active, setActive] = useState<{device: Device; update: Revision}>()
  const endpoint = new URL(`editions/${encodeURIComponent(edition)}/display`, api)

  async function open() {
    setMessage('')
    setWorking(true)
    try {
      const result = await fetch(new URL('devices', api), {signal: AbortSignal.timeout(5000)})
      if (!result.ok) throw new Error()
      setDevices(await result.json() as Device[])
    } catch {
      setMessage('Could not load paired displays.')
    } finally {
      setWorking(false)
    }
  }

  async function show(device: Device) {
    const position = currentPosition()
    if (!position) return
    setWorking(true)
    setMessage('')
    try {
      const result = await send(api, endpoint.href,
        {deviceId: device.id, ...position}, AbortSignal.timeout(5000))
      if (!result.ok) throw new Error()
      setDevices(undefined)
      setActive({device, update: await result.json() as Revision})
      setMessage(`Position shared with ${device.name}.`)
    } catch {
      setMessage('Could not share this position. Check that the display is paired.')
    } finally {
      setWorking(false)
    }
  }

  async function update() {
    const position = currentPosition()
    if (!active || !position || working) return
    setWorking(true)
    const body: components['schemas']['DisplayCommand'] = {
      deviceId: active.device.id, ...active.update, operationId: crypto.randomUUID(), ...position,
    }
    try {
      const result = await fetch(endpoint, {
        method: 'PUT', headers: {'Content-Type': 'application/json'}, body: JSON.stringify(body),
        signal: AbortSignal.timeout(5000),
      })
      if (result.status === 409) {
        setActive(undefined)
        setMessage('The display session changed or expired. Share the position again.')
        return
      }
      if (!result.ok) throw new Error()
      setActive({...active, update: await result.json() as Revision})
      setMessage('Display position updated.')
    } catch {
      setMessage('Could not update the display. Share the position again if the connection was interrupted.')
    } finally {
      setWorking(false)
    }
  }

  return <VStack gap={2}>
    <Button label={devices ? 'Close display picker' : 'Show current word on TV'} variant="ghost" isDisabled={working}
      onClick={() => devices ? setDevices(undefined) : void open()} />
    {active && <form onSubmit={event => { event.preventDefault(); void update() }}>
      <Button label="Update TV position" variant="secondary" type="submit" isDisabled={working} />
    </form>}
    {devices?.length === 0 && <Text>Pair a display from Library first.</Text>}
    {devices?.map(device => <VStack gap={1} key={device.id}>
      <Button label={`Read together on ${device.name}`} isDisabled={working} onClick={() => onShared(device.id)} />
      <Button label={`Show on ${device.name}`} variant="secondary" isDisabled={working} onClick={() => void show(device)} />
    </VStack>)}
    {message && <Text role="status">{message}</Text>}
  </VStack>
}
