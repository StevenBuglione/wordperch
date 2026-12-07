import type { Gateway } from './kavita'
import { APP_VERSION } from './version'

export type DiagnosticDetail = Record<string,string | number | boolean | undefined>
export type DiagnosticEvent = {id:string; run:string; at:number; version:string; event:string; data:DiagnosticDetail}
export type DiagnosticMark = (event: string, data?: DiagnosticDetail) => void
const setting = 'wordperch.diagnostics'
const pending = 'wordperch.diagnostics.pending'
const pilot = import.meta.env.VITE_WORDPERCH_PRIVATE_DIAGNOSTICS === '1'

export function diagnosticPreference() {
  try {return (localStorage.getItem(setting) ?? String(pilot)) === 'true'} catch {return pilot}
}

export function createDiagnostics(gateway: () => Gateway | null, snapshot: () => DiagnosticDetail) {
  const run = crypto.randomUUID()
  let enabled = diagnosticPreference()
  let queue: DiagnosticEvent[] = []
  let destination = ''
  let timer: ReturnType<typeof setTimeout> | undefined
  let sending = false

  function persist() {
    try {
      if (queue.length) localStorage.setItem(pending,JSON.stringify({destination,queue}))
      else localStorage.removeItem(pending)
    } catch {}
  }

  function useDestination(url: string) {
    if (destination === url) return
    queue = []
    try {
      const saved = JSON.parse(localStorage.getItem(pending) ?? 'null')
      if (saved?.destination === url && Array.isArray(saved.queue)) queue = saved.queue.slice(-200)
    } catch {}
    destination = url
  }

  async function flush() {
    clearTimeout(timer)
    timer = undefined
    const server = gateway()
    if (!enabled || !server || sending || !navigator.onLine) return
    useDestination(server.url)
    if (!queue.length) return
    sending = true
    const batch = queue.slice(0,35)
    try {
      await server.sendDiagnostics(batch)
      if (destination === server.url) {
        const sent = new Set(batch.map(({id}) => id))
        queue = queue.filter(({id}) => !sent.has(id))
        persist()
      }
    } catch {return}
    finally {sending = false}
    if (queue.length) timer = setTimeout(() => void flush(),300)
  }

  const mark: DiagnosticMark = (event,data) => {
    if (!enabled) return
    const server = gateway()
    if (!server) return
    useDestination(server.url)
    queue.push({id:crypto.randomUUID(),run,at:Date.now(),version:APP_VERSION,event,data:{...snapshot(),...data}})
    if (queue.length > 200) queue.shift()
    persist()
    timer ??= setTimeout(() => void flush(),500)
  }

  function setEnabled(value: boolean) {
    enabled = value
    try {localStorage.setItem(setting,String(value))} catch {}
    if (value) mark('diagnostics.enabled')
    else {
      queue = []
      clearTimeout(timer)
      timer = undefined
      persist()
    }
  }

  return {mark,flush,setEnabled}
}
