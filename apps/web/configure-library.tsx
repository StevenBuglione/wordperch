import { useState, type FormEvent } from 'react'
import { Button } from '@astryxdesign/core/Button'
import { Section, VStack } from '@astryxdesign/core/Layout'
import { Heading, Text } from '@astryxdesign/core/Text'
import { TextInput } from '@astryxdesign/core/TextInput'
import type { components } from './setup.generated'

export function ConfigureLibrary({ api, onConnected }: { api: URL; onConnected: (version: string) => void }) {
  const [origin, setOrigin] = useState('')
  const [authKey, setAuthKey] = useState('')
  const [working, setWorking] = useState(false)
  const [message, setMessage] = useState('')

  async function connect(event: FormEvent) {
    event.preventDefault()
    if (working) return
    setMessage('')
    setWorking(true)
    try {
      const request: components['schemas']['LibraryConfiguration'] = {origin: origin.trim(), authKey: authKey.trim()}
      const response = await fetch(new URL('admin/library', api), {
        method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify(request),
      })
      if (response.ok) {
        const result: components['schemas']['LibraryConfigured'] = await response.json()
        setAuthKey('')
        onConnected(result.version)
      } else {
        const failure: components['schemas']['Error'] = await response.json()
        setMessage(failure.code === 'installation_key_required'
          ? 'On the server, run docker compose exec wordperch wordperch admin init-key. Then try again.'
          : failure.code === 'invalid_kavita_ca' ? 'Check that the mounted Kavita CA bundle contains readable CA certificates.'
          : failure.code === 'upstream_tls_error' ? 'Kavita certificate verification failed. Check the hostname, certificate validity and trusted CA.'
          : failure.code === 'upstream_dns_error' ? 'The WordPerch server cannot resolve the Kavita hostname. Check its address and DNS settings.'
          : response.status === 401 ? 'Kavita rejected the verification key.'
          : response.status === 409 ? 'This installation is already bound to a different Kavita origin.'
          : response.status === 422 ? 'Check the Kavita URL and verification key format.'
          : 'Could not verify Kavita. Check the server address, TLS and supported version.')
      }
    } catch {
      setMessage('Could not reach WordPerch. Try again.')
    } finally {
      setWorking(false)
    }
  }

  return <Section><VStack gap={2}>
    <Heading level={2}>Connect Kavita</Heading>
    <Text>Use the URL reachable from this server. For managed Kavita, enter http://kavita:5000.</Text>
    <form onSubmit={event => void connect(event)}>
      <VStack gap={2}>
        <TextInput label="Kavita server URL" type="url" value={origin} onChange={setOrigin} isRequired />
        <TextInput label="Verification Auth Key" type="password" value={authKey} onChange={setAuthKey}
          autoComplete="off" isRequired description="Used once to verify the connection." />
        {message && <Text role="alert">{message}</Text>}
        <Button label="Verify and connect" type="submit" isDisabled={working || !origin.trim() || !authKey.trim()} />
      </VStack>
    </form>
  </VStack></Section>
}
