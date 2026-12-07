import { useEffect, useRef, useState, type FormEvent } from 'react'
import { Button } from '@astryxdesign/core/Button'
import { HStack, Section, VStack } from '@astryxdesign/core/Layout'
import { Heading, Text } from '@astryxdesign/core/Text'
import { TextInput } from '@astryxdesign/core/TextInput'
import { List, ListItem } from '@astryxdesign/core/List'
import type { components } from './setup.generated'

type Reader = components['schemas']['Reader']
type Copy = components['schemas']['ReadingCopy']
type Page = components['schemas']['Shelf']

export function ReaderShelf({ api }: { api: URL }) {
  const [reader, setReader] = useState<Reader>()
  const [checked, setChecked] = useState(false)
  const [key, setKey] = useState('')
  const [search, setSearch] = useState('')
  const [query, setQuery] = useState('')
  const [page, setPage] = useState(1)
  const [shelf, setShelf] = useState<Page>()
  const [error, setError] = useState('')
  const [pending, setPending] = useState(false)
  const [copy, setCopy] = useState<Copy>()
  const [spine, setSpine] = useState(0)
  const [opening, setOpening] = useState<string>()
  const preparation = useRef<AbortController | null>(null)

  useEffect(() => () => preparation.current?.abort(), [])

  useEffect(() => {
    const abort = new AbortController()
    async function restore() {
      try {
        const response = await fetch(new URL('me', api), {signal: abort.signal})
        if (response.ok) {
          const profile: Reader | components['schemas']['Owner'] = await response.json()
          if (profile.role === 'reader') setReader(profile)
        }
      } catch {
        if (!abort.signal.aborted) setError('Cannot reach the server.')
      } finally {
        if (!abort.signal.aborted) setChecked(true)
      }
    }
    void restore()
    return () => abort.abort()
  }, [api])

  useEffect(() => {
    if (!reader) return
    const abort = new AbortController()
    const url = new URL('books', api)
    url.search = new URLSearchParams({query, page: String(page)}).toString()
    setShelf(undefined)
    setError('')
    async function load() {
      try {
        const response = await fetch(url, {signal: abort.signal})
        if (abort.signal.aborted) return
        if (response.status === 401) {
          setReader(undefined)
          setError('Your Kavita access changed. Sign in with a current Auth Key.')
        } else if (response.ok) {
          const result: Page = await response.json()
          if (!abort.signal.aborted) setShelf(result)
        } else {
          setError('Kavita is unavailable or denied access to this catalog.')
        }
      } catch {
        if (!abort.signal.aborted) setError('Cannot reach the server.')
      }
    }
    void load()
    return () => abort.abort()
  }, [api, page, query, reader])

  async function signIn(event: FormEvent) {
    event.preventDefault()
    if (pending) return
    setError('')
    setPending(true)
    try {
      const request: components['schemas']['SignInRequest'] = {key: key.trim()}
      const response = await fetch(new URL('auth/kavita', api), {
        method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify(request),
      })
      if (!response.ok) {
        setError(response.status === 401 ? 'Kavita rejected that Auth Key.' :
          response.status === 403 ? 'Reader admission is closed. Contact the instance owner.' :
          'Cannot sign in. Check the Auth Key and confirm that Kavita is reachable.')
        return
      }
      setKey('')
      setReader(await response.json())
    } catch {
      setError('Cannot reach the server.')
    } finally {
      setPending(false)
    }
  }

  async function signOut() {
    try {
      const response = await fetch(new URL('auth/logout', api), {method: 'POST'})
      if (!response.ok) throw new Error()
      preparation.current?.abort()
      setCopy(undefined)
      setOpening(undefined)
      setShelf(undefined)
      setError('')
      setQuery('')
      setSearch('')
      setPage(1)
      setReader(undefined)
    } catch {
      setError('Could not sign out. Try again.')
    }
  }

  async function openBook(book: Page['books'][number]) {
    preparation.current?.abort()
    const abort = new AbortController()
    preparation.current = abort
    setOpening(book.title)
    setError('')
    try {
      const response = await fetch(new URL(`books/${encodeURIComponent(book.id)}/prepare`, api), {
        method: 'POST', signal: abort.signal,
      })
      if (abort.signal.aborted) return
      if (!response.ok) {
        setError(response.status === 403 ? 'Your Kavita account can browse this book but cannot download it.' :
          response.status === 409 ? 'This item has several possible editions. Open it in Kavita to choose an edition.' :
          response.status === 422 ? 'This file cannot be read as a supported EPUB.' : 'Could not open the book.')
        return
      }
      const result: Copy = await response.json()
      if (abort.signal.aborted) return
      for (const resource of result.resources) {
        const bytes = new Uint8Array(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(resource.text)))
        const digest = [...bytes].map(byte => byte.toString(16).padStart(2, '0')).join('')
        if (digest !== resource.textSha256 || resource.text.length !== resource.utf16Length) {
          setError('The download did not match the book manifest. Try again.')
          return
        }
      }
      if (abort.signal.aborted) return
      setSpine(result.resources.findIndex(resource => resource.text))
      setCopy(result)
    } catch {
      if (!abort.signal.aborted) setError('Could not read the downloaded text. Check the connection and try again.')
    } finally {
      if (preparation.current === abort) {
        preparation.current = null
        setOpening(undefined)
      }
    }
  }

  if (copy && reader) {
    const resource = copy.resources[spine]
    const nav = (step: number) => {
      for (let index = spine + step; index >= 0 && index < copy.resources.length; index += step) {
        if (copy.resources[index].text) {
          setSpine(index)
          return
        }
      }
    }
    return <Section><VStack gap={4}>
      <HStack gap={2} wrap="wrap">
        <Button label="Back to library" variant="ghost" onClick={() => setCopy(undefined)} />
        <Button label="Sign out" variant="ghost" onClick={() => void signOut()} />
      </HStack>
      <Heading level={2}>{copy.title}</Heading>
      <Text type="supporting">Section {spine + 1} of {copy.resources.length}</Text>
      <VStack gap={2}>{resource.text.split('\n\n').map((paragraph, index) =>
        <Text key={index} as="p">{paragraph}</Text>
      )}</VStack>
      <HStack gap={2} wrap="wrap">
        <Button label="Previous section" variant="secondary" onClick={() => nav(-1)}
          isDisabled={!copy.resources.slice(0, spine).some(item => item.text)} />
        <Button label="Next section" variant="secondary" onClick={() => nav(1)}
          isDisabled={!copy.resources.slice(spine + 1).some(item => item.text)} />
      </HStack>
    </VStack></Section>
  }

  return <Section><VStack gap={2}>
    <Heading level={2}>{reader ? 'Library' : 'Reader sign-in'}</Heading>
    {error && <Text role="alert">{error}</Text>}
    {opening && <HStack gap={2} wrap="wrap">
      <Text role="status">Opening {opening}…</Text>
      <Button label="Cancel" variant="ghost" onClick={() => preparation.current?.abort()} />
    </HStack>}
    {!checked && <Text role="status">Checking reader session…</Text>}
    {checked && !reader && <form onSubmit={event => void signIn(event)}>
      <VStack gap={2}>
        <Text>Use an Auth Key from your own Kavita account.</Text>
        <TextInput label="Kavita Auth Key" type="password" value={key} onChange={setKey} isRequired autoComplete="off" />
        <Button type="submit" label="Sign in" isDisabled={pending || !key.trim()} />
      </VStack>
    </form>}
    {reader && <>
      <HStack gap={2} wrap="wrap">
        <Text>Signed in as {reader.name}</Text>
        <Button variant="ghost" label="Sign out" onClick={() => void signOut()} />
      </HStack>
      <form onSubmit={event => { event.preventDefault(); setPage(1); setQuery(search.trim()) }}>
        <HStack gap={2} vAlign="end" wrap="wrap">
          <TextInput label="Search books" type="search" value={search} onChange={setSearch} />
          <Button label="Search" type="submit" />
        </HStack>
      </form>
      {!shelf && !error && <Text role="status">Loading library…</Text>}
      {shelf && <>
        {shelf.books.length === 0 ? <Text role="status">No books found.</Text> :
          <List aria-label="Books">{shelf.books.map(book =>
            <ListItem key={book.id} label={book.title} description={book.library}
              onClick={() => void openBook(book)} />
          )}</List>}
        {(page > 1 || shelf.nextPage) && <HStack gap={2}>
          {page > 1 && <Button label="Previous page" variant="secondary" onClick={() => setPage(page - 1)} />}
          {shelf.nextPage && <Button label="Next page" variant="secondary" onClick={() => setPage(shelf.nextPage!)} />}
        </HStack>}
      </>}
    </>}
  </VStack></Section>
}
