import type { Gateway } from './kavita'

export type ConversationTurn = {id:string; created:number; question:string; reply:string; title:string; chapter:string}
export type ConversationPage = {entries:ConversationTurn[]; cursor:string | null}

export function createAssistantMemory(gateway: () => Gateway | null) {
  const pending = new Map<string,ConversationTurn[]>()
  const syncing = new Set<string>()
  const key = (url: string) => 'wordperch.assistant-outbox:' + url

  function queue(url: string) {
    if (pending.has(url)) return pending.get(url)!
    let entries: ConversationTurn[] = []
    try { entries = JSON.parse(localStorage.getItem(key(url)) ?? '[]') } catch {}
    pending.set(url,Array.isArray(entries) ? entries : [])
    return pending.get(url)!
  }

  function persist(url: string, entries: ConversationTurn[]) {
    try {
      if (entries.length) localStorage.setItem(key(url),JSON.stringify(entries))
      else localStorage.removeItem(key(url))
    } catch {} // Keep the in-memory queue if the WebView disallows local storage.
  }

  async function sync() {
    const server = gateway()
    if (!server || syncing.has(server.url)) return
    const entries = queue(server.url)
    syncing.add(server.url)
    try {
      while (entries.length) {
        await server.saveAssistantTurn(entries[0])
        entries.shift()
        persist(server.url,entries)
      }
    } catch {} // Retry on reconnect or the next periodic sync.
    finally { syncing.delete(server.url) }
  }

  function remember(question: string, reply: string, title: string, chapter: string) {
    const server = gateway()
    if (!server || !question.trim() || !reply.trim()) return
    const entries = queue(server.url)
    entries.push({id:crypto.randomUUID(),created:Date.now(),question:question.slice(0,1000),reply:reply.slice(0,2200),
      title:title.slice(0,250),chapter:chapter.slice(0,250)})
    persist(server.url,entries)
    void sync()
  }

  async function context(question: string, signal: AbortSignal) {
    const server = gateway()
    if (!server) return []
    const [matches,recent] = await Promise.all([
      server.assistantHistory(question,undefined,4,signal).catch(() => undefined),
      server.assistantHistory('',undefined,3,signal).catch(() => undefined),
    ])
    const entries = [...queue(server.url).slice(-3).reverse(),...matches?.entries ?? [],...recent?.entries ?? []]
    return Array.from(new Map(entries.map(entry => [entry.id,entry])).values()).slice(0,5)
  }

  return {sync,remember,context}
}
