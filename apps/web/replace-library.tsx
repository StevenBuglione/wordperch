import { useState, type FormEvent } from 'react'
import { Button } from '@astryxdesign/core/Button'
import { Section, VStack } from '@astryxdesign/core/Layout'
import { Heading, Text } from '@astryxdesign/core/Text'
import { TextInput } from '@astryxdesign/core/TextInput'
import type { components } from './setup.generated'

type Preview = components['schemas']['SourceReplacementPreview']

export function ReplaceLibrary({ api, onReplaced }: { api: URL; onReplaced: (generation: number) => void }) {
  const [expanded, setExpanded] = useState(false)
  const [origin, setOrigin] = useState('')
  const [authKey, setAuthKey] = useState('')
  const [review, setReview] = useState<Preview>()
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')

  async function submit(event: FormEvent) {
    event.preventDefault()
    if (busy) return
    setBusy(true)
    setError('')
    try {
      const key = authKey.trim()
      const request = review ? { reviewId: review.reviewId, authKey: key } : { origin: origin.trim(), authKey: key }
      const response = await fetch(new URL(`admin/library/replacement/${review ? 'activate' : 'preview'}`, api), {
        method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify(request),
      })
      if (!response.ok) {
        const failure: components['schemas']['Error'] = await response.json()
        setError(response.status === 409 ? 'The review or Kavita installation changed. Review the replacement again.'
          : response.status === 401 || failure.code === 'kavita_admin_required' ? 'Enter an Auth Key from a Kavita administrator.'
            : 'Could not verify the replacement. Check the server address, certificate and verification key.')
        if (response.status === 409) setReview(undefined)
        return
      }
      if (!review) {
        setReview(await response.json() as Preview)
        return
      }
      const replacement: components['schemas']['SourceReplacementResult'] = await response.json()
      setAuthKey('')
      setOrigin('')
      setReview(undefined)
      setExpanded(false)
      onReplaced(replacement.generation)
    } catch {
      setError('Could not reach WordPerch. Try again.')
    } finally {
      setBusy(false)
    }
  }

  return <Section><VStack gap={2}>
    <Heading level={2}>Replace Kavita</Heading>
    {!expanded ? <Button variant="ghost" label="Review a new library source" onClick={() => setExpanded(true)} /> :
      <form onSubmit={event => void submit(event)}><VStack gap={2}>
        {review ? <>
          <Text>{review.origin} · Kavita {review.version} · {review.availableLibraries} libraries</Text>
          <Text>{review.matchesCurrentInstallation ? 'Kavita reports the current installation ID.' :
            'Kavita reports a new or previously unverified installation ID.'}</Text>
          <Text>Switch from generation {review.currentGeneration} to {review.nextGeneration}.</Text>
          <Text>Archive {review.archived.readers} reader links, {review.archived.titles} titles and {review.archived.checkpoints} reading positions. Readers will need to sign in again.</Text>
        </> : <>
          <Text>Use this when you rebuild Kavita or move to a different installation. The review leaves your current library active.</Text>
          <TextInput label="Replacement Kavita URL" type="url" value={origin} onChange={setOrigin} isRequired />
          <TextInput label="Administrator Auth Key" type="password" value={authKey} onChange={setAuthKey}
            autoComplete="off" isRequired />
        </>}
        {error && <Text role="alert">{error}</Text>}
        <Button type="submit" label={review ? 'Activate replacement' : 'Review replacement'}
          isDisabled={busy || !origin.trim() || !authKey.trim()} />
        <Button type="button" variant="ghost" label="Cancel" isDisabled={busy} onClick={() => {
          setExpanded(false)
          setAuthKey('')
          setReview(undefined)
          setError('')
        }} />
      </VStack></form>}
  </VStack></Section>
}
