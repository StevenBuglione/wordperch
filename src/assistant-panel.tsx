import { useState } from 'react'
import { createRoot } from 'react-dom/client'
import { Button } from '@astryxdesign/core/Button'
import { HStack, VStack } from '@astryxdesign/core/Stack'
import { List, ListItem } from '@astryxdesign/core/List'
import { Text } from '@astryxdesign/core/Text'
import { TextInput } from '@astryxdesign/core/TextInput'
import type { AssistantView } from './reading-assistant'

function Panel({view, send, close, chooseBook}: {view: AssistantView; send: (text: string) => void; close: () => void; chooseBook:(id:string)=>void}) {
  const [draft,setDraft] = useState('')
  const [query,setQuery] = useState('')
  const busy = view.phase === 'thinking' || view.phase === 'transcribing'
  return <VStack gap={2} className="notebook-panel">
    <HStack as="header" hAlign="between" gap={2}>
      <h2>{view.name}</h2><Button label="Back to reading" variant="ghost" clickAction={close}/>
    </HStack>
    <small>{view.chapter}</small>
    {view.heading && <h3>{view.heading}</h3>}
    <p role="status">{view.message}</p>
    {view.evidence && <blockquote>{view.evidence}</blockquote>}
    {view.sections?.map((section,i)=><details key={i}><summary>{section.label}</summary><p>{section.body}</p><blockquote>{section.evidence}</blockquote></details>)}
    {Boolean(view.bookChoices?.length) && <VStack gap={1} as="section" aria-label="Matching editions">
      <List hasDividers edge="flush">{view.bookChoices?.map(book=><ListItem key={book.id}
        label={<Text>{book.title||book.label}</Text>} description={book.author && <Text type="supporting">{book.author}</Text>}
        aria-label={book.label} isDisabled={busy} onClick={()=>chooseBook(book.id)}/>)}</List>
    </VStack>}
    {view.hasDraft && <HStack gap={1} wrap="wrap" aria-label="Draft actions">
      <Button label="Review with passage" variant="secondary" isDisabled={busy} clickAction={()=>send('Compare my draft with the passage')}/>
      <Button label="Save draft" isDisabled={busy} clickAction={()=>send('Save my draft')}/>
      <Button label="Discard draft" variant="ghost" isDisabled={busy} clickAction={()=>send('Discard my draft')}/>
    </HStack>}
    {view.conversations && <VStack gap={2} as="section" aria-label="Past conversations">
      <form onSubmit={event => {event.preventDefault();send('Show conversation history ' + query)}}>
        <HStack gap={1} vAlign="end">
          <TextInput label="Search conversations" value={query} onChange={setQuery} hasClear width="100%" />
          <Button type="submit" label="Search" />
        </HStack>
      </form>
      {view.conversations.entries.map(entry => <details key={entry.id}>
        <summary>{entry.question}</summary>
        <small>{[entry.title,entry.chapter,new Date(entry.created).toLocaleDateString()].filter(Boolean).join(' · ')}</small>
        <p>{entry.reply}</p>
      </details>)}
      {view.conversations.cursor && <Button label="Older conversations" variant="ghost" clickAction={() => send('Older conversations')} />}
    </VStack>}
    <form onSubmit={event => {
      event.preventDefault()
      if (busy || !draft.trim()) return
      send(draft)
      setDraft('')
    }}>
      <VStack gap={1}>
        <TextInput label="Ask or give a command" width="100%" value={draft} onChange={setDraft} isDisabled={busy} />
        <HStack gap={1} wrap="wrap">
          <Button type="submit" label="Send" isDisabled={busy || !draft.trim()} />
          {!view.hasDraft && !view.bookChoices?.length && <Button type="button" label="Open library" variant="secondary" isDisabled={busy} clickAction={() => send('Open my library')} />}
          {!view.hasDraft && !view.bookChoices?.length && <Button type="button" label="Review chapter" variant="secondary" isDisabled={busy} clickAction={() => send('Review this chapter.')} />}
          {!view.conversations && <Button type="button" label="Past conversations" variant="ghost" isDisabled={busy}
            clickAction={() => send('Show conversation history')} />}
        </HStack>
      </VStack>
    </form>
  </VStack>
}

export function createAssistantPanel(dialog: HTMLDialogElement, send: (text: string) => void, close: () => void, chooseBook:(id:string)=>void) {
  const root = createRoot(dialog.querySelector('section')!)
  dialog.addEventListener('cancel', event => { event.preventDefault(); close() })
  return (view: AssistantView | undefined) => {
    root.render(view ? <Panel view={view} send={send} close={close} chooseBook={chooseBook}/> : null)
    if (view && !dialog.open) dialog.showModal()
    if (!view && dialog.open) dialog.close()
  }
}
