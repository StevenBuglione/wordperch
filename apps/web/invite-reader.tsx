import { useState, type FormEvent } from 'react'
import { Button } from '@astryxdesign/core/Button'
import { Section, VStack } from '@astryxdesign/core/Layout'
import { Heading, Text } from '@astryxdesign/core/Text'
import { TextInput } from '@astryxdesign/core/TextInput'
import type { components } from './setup.generated'

export function InviteReader({ api }: { api: URL }) {
  const [name, setName] = useState('')
  const [invitation, setInvitation] = useState<components['schemas']['ReaderInvitation']>()
  const [error, setError] = useState('')
  const [pending, setPending] = useState(false)

  async function issue(event: FormEvent) {
    event.preventDefault()
    if (pending) return
    setPending(true)
    setInvitation(undefined)
    setError('')
    try {
      const request: components['schemas']['InviteReaderRequest'] = {upstreamName: name.trim()}
      const response = await fetch(new URL('admin/reader-invitations', api), {
        method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify(request),
      })
      if (!response.ok) {
        setError(response.status === 409 ? 'There are too many active invitations. Try again when one expires.' :
          response.status === 403 ? 'Recover the owner session to invite a reader.' : 'Could not create an invitation. Try again.')
        return
      }
      setInvitation(await response.json())
    } catch {
      setError('Cannot reach the server.')
    } finally {
      setPending(false)
    }
  }

  return <Section><VStack gap={2}>
    <Heading level={2}>Invite a reader</Heading>
    <form onSubmit={event => void issue(event)}><VStack gap={2}>
      <TextInput label="Exact Kavita username" value={name} onChange={setName} isRequired autoComplete="off" />
      <Button label="Create invitation" type="submit" isDisabled={pending || !name.trim() || name.trim().length > 80} />
    </VStack></form>
    {invitation && <VStack gap={1}>
      <Text>Share this one-time code with the reader. It expires in one hour.</Text>
      <TextInput label="New invitation code" value={invitation.code} isReadOnly />
    </VStack>}
    {error && <Text role="alert">{error}</Text>}
  </VStack></Section>
}
