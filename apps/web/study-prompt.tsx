import { useEffect, useState } from 'react'
import { Button } from '@astryxdesign/core/Button'
import { VStack } from '@astryxdesign/core/Layout'
import { Heading, Text } from '@astryxdesign/core/Text'
import type { components } from './setup.generated'

type Status = components['schemas']['LocalProviderStatus']
type Question = components['schemas']['StudyPrompt']

export function StudyPrompt({ api, edition, href }: { api: URL; edition: string; href: string }) {
  const [status, setStatus] = useState<Status>()
  const [open, setOpen] = useState(false)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [question, setQuestion] = useState<Question>()
  const [explain, setExplain] = useState(false)

  useEffect(() => {
    const abort = new AbortController()
    void fetch(new URL('reader/local-provider', api), {signal: abort.signal}).then(async response => {
      if (response.ok) setStatus(await response.json() as Status)
    }).catch(() => {})
    return () => abort.abort()
  }, [api])

  async function generate() {
    setBusy(true)
    setError('')
    setQuestion(undefined)
    setExplain(false)
    try {
      const body: components['schemas']['StudyPromptRequest'] = {href, consent: true}
      const response = await fetch(new URL(`editions/${encodeURIComponent(edition)}/study-prompt`, api), {
        method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify(body),
        signal: AbortSignal.timeout(35000),
      })
      if (response.ok) setQuestion(await response.json() as Question)
      else if (response.status === 409) setError('Read from the start of this section in the speed reader, then try again.')
      else if (response.status === 422) setError('The model did not return a verifiable quotation. Try again.')
      else if (response.status === 429) setError('The local model is busy. Try again shortly.')
      else setError('The local model is unavailable.')
    } catch {
      setError('Could not reach the local model.')
    } finally {
      setBusy(false)
    }
  }

  if (!status?.enabled) return null
  return <VStack gap={2}>
    <Button label={open ? 'Close study question' : 'Study question'} variant="ghost" onClick={() => setOpen(!open)} isDisabled={busy} />
    {open && <>
      <Heading level={3}>Review what you read</Heading>
      <Text>{status.ready ? `Generate a question from your confirmed reading with ${status.model} on this server.` :
        'The configured local model is unavailable.'}</Text>
      {busy && <Text role="status">Generating a question…</Text>}
      {error && <Text role="alert">{error}</Text>}
      {question && <>
        <Text>{question.question}</Text>
        <Button label={explain ? 'Hide source passage' : 'Show source passage'} variant="secondary" onClick={() => setExplain(!explain)} />
        {explain && <Text>“{question.quote}”</Text>}
      </>}
      <Button label="Generate with local model" isDisabled={busy || !status.ready} onClick={() => void generate()} />
    </>}
  </VStack>
}
