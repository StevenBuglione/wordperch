import { useEffect, useState, type FormEvent } from 'react'
import { Button } from '@astryxdesign/core/Button'
import { Layout, LayoutContent, LayoutHeader, Section, VStack } from '@astryxdesign/core/Layout'
import { Heading, Text } from '@astryxdesign/core/Text'
import { TextInput } from '@astryxdesign/core/TextInput'
import type { components } from './setup.generated'

type Pairing = components['schemas']['DisplayCode']
type Candidate = components['schemas']['DisplayCandidate']
type Device = components['schemas']['DisplayDevice']

function send(api: URL, route: string, body: unknown, signal?: AbortSignal) {
  return fetch(new URL(route, api), {
    method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify(body), signal,
  })
}

export function DisplayPairing({ api }: { api: URL }) {
  const [pairing, setPairing] = useState<Pairing>()
  const [device, setDevice] = useState<Device>()
  const [checking, setChecking] = useState(true)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const approvalUrl = new URL('../../reader/', api)

  useEffect(() => {
    const abort = new AbortController()
    async function restore() {
      const response = await fetch(new URL('display', api), {signal: abort.signal})
      if (response.ok) setDevice(await response.json() as Device)
      else if (response.status !== 401) throw new Error()
    }
    void restore().catch(() => {
      if (!abort.signal.aborted) setError('Could not reach WordPerch. Try again.')
    }).finally(() => { if (!abort.signal.aborted) setChecking(false) })
    return () => abort.abort()
  }, [api])

  useEffect(() => {
    if (!pairing) return
    const abort = new AbortController()
    let interval: number
    const poll = async () => {
      try {
        const response = await send(api, `pairings/${pairing.id}/exchange`, {proof: pairing.proof}, abort.signal)
        if (response.ok) {
          setDevice(await response.json() as Device)
          setPairing(undefined)
          return
        }
        if (response.status === 404) {
          setPairing(undefined)
          setError('The pairing code has expired. Start again for a new code.')
          return
        }
      } catch {
        if (abort.signal.aborted) return
      }
      if (!abort.signal.aborted) interval = window.setTimeout(() => void poll(), 5000)
    }
    interval = window.setTimeout(() => void poll(), 3000)
    return () => { window.clearTimeout(interval); abort.abort() }
  }, [api, pairing])

  useEffect(() => {
    if (!device) return
    const abort = new AbortController()
    const timer = window.setInterval(() => {
      void fetch(new URL('display', api), {signal: abort.signal}).then(response => {
        if (response.status === 401) {
          setDevice(undefined)
          setError('This display was disconnected. Pair again to continue.')
        }
      }).catch(() => {})
    }, 5000)
    return () => { window.clearInterval(timer); abort.abort() }
  }, [api, device])

  async function start() {
    setBusy(true)
    setError('')
    try {
      const response = await send(api, 'pairings', {name: 'WordPerch TV'}, AbortSignal.timeout(5000))
      if (!response.ok) throw new Error()
      setPairing(await response.json() as Pairing)
    } catch {
      setError('Could not start pairing. Check your connection and try again.')
    } finally {
      setBusy(false)
    }
  }

  async function disconnect() {
    try {
      const response = await fetch(new URL('display', api), {method: 'DELETE', signal: AbortSignal.timeout(5000)})
      if (!response.ok) throw new Error()
      setDevice(undefined)
    } catch {
      setError('Could not disconnect this display. Try again.')
    }
  }

  return <Layout height="auto" contentWidth={720} header={<LayoutHeader><Heading level={1}>WordPerch TV</Heading></LayoutHeader>}
    content={<LayoutContent><Section><VStack gap={4}>
      {error && <Text role="alert">{error}</Text>}
      {checking ? <Text role="status">Connecting…</Text> : device ? <>
        <Heading level={2}>Display connected</Heading>
        <Text>{device.name}</Text>
        <Button label="Disconnect display" variant="secondary" onClick={() => void disconnect()} />
      </> : pairing ? <>
        <Heading level={2}>Pair this display</Heading>
        <Text>On your phone, open {approvalUrl.href} and choose Pair a display.</Text>
        <Text type="display-2" data-pairing-code>{pairing.code}</Text>
        <Button label="Cancel" variant="secondary" onClick={() => setPairing(undefined)} />
      </> : <Button label="Start pairing" onClick={() => void start()} isDisabled={busy} />}
    </VStack></Section></LayoutContent>} />
}

export function ManageDisplays({ api }: { api: URL }) {
  const [open, setOpen] = useState(false)
  const [code, setCode] = useState('')
  const [candidate, setCandidate] = useState<Candidate>()
  const [devices, setDevices] = useState<Device[]>([])
  const [message, setMessage] = useState('')
  const [busy, setBusy] = useState(false)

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

  async function submit(event: FormEvent) {
    event.preventDefault()
    if (busy) return
    setBusy(true)
    setMessage('')
    try {
      const response = await send(api, candidate ? `pairings/${candidate.id}/approve` : 'pairings/review', {code})
      if (!response.ok) {
        setCandidate(undefined)
        setMessage(response.status === 404 ? 'That code is expired or already used. Get a new code from the TV.'
          : 'Could not approve this display. Try again.')
      } else if (candidate) {
        setMessage(`${candidate.name} approved. The TV will connect shortly.`)
        setCandidate(undefined)
        setCode('')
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
        <Button type="submit" label={candidate ? 'Approve display' : 'Review code'} isDisabled={busy || code.length !== 8} />
        {candidate && <Button type="button" label="Use a different code" variant="ghost" onClick={() => setCandidate(undefined)} />}
      </VStack></form>
      {message && <Text role="status">{message}</Text>}
      <Button label="Refresh paired displays" variant="ghost" onClick={() => void refresh().catch(() => setMessage('Could not load your displays.'))} />
      {devices.map(device => <Button key={device.id} label={`Revoke ${device.name}`} variant="secondary"
        onClick={() => void revoke(device)} />)}
    </>}
  </VStack>
}
