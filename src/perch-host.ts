import type {FlowReadApp, HeadsetFrame} from './app'
import {compose, type GlassesView} from './glasses-layout'
import {directMenuAction,headsetMenuItems,type ReaderEventAction} from './events'

type Port = {postMessage(value: unknown):void}
function playbackPort() {
  return (window as Window & {webkit?:{messageHandlers?:{perchPlayback?:{postMessage(data:unknown):Promise<boolean|{
    ok:boolean;nativeMs:number;displayWaitMs:number;gattWaitMs:number;encodeMs?:number;writeMs?:number;ackMs?:number;
    imageBytes?:number;codec?:string;protectedDataAvailable?:boolean
  }>}}}}).webkit?.messageHandlers?.perchPlayback
}

export function waitForNativePlayback(milliseconds:number) {
  const port = playbackPort()
  if (!port) return
  if (!document.hidden) return port.postMessage({wait:milliseconds}).then(value=>value===true)
  const tick = crypto.randomUUID()
  return new Promise<boolean>((resolve,reject)=>{
    const done=(result:boolean)=>{
      pendingTicks.delete(tick)
      resolve(result)
    }
    pendingTicks.set(tick,done)
    const host=window as Window & {perchPlaybackTick?:(id:string)=>void}
    host.perchPlaybackTick ??= id=>pendingTicks.get(id)?.(true)
    void port.postMessage({wait:milliseconds,tick}).then(value=>done(value===true),error=>{
      pendingTicks.delete(tick)
      reject(error)
    })
  })
}
const pendingTicks = new Map<string,(ok:boolean)=>void>()
export function nativeHostPort(): Port | undefined {
  if(location.origin !== 'capacitor://localhost' && !(location.protocol==='capacitor:' && location.hostname==='localhost')) return
  return (window as Window & {webkit?:{messageHandlers?:{perchGateway?:Port}}}).webkit?.messageHandlers?.perchGateway
}
export async function playHostReply(text: string, signal: AbortSignal, progress?: (ratio:number)=>void) {
  const handlers = (window as Window & {webkit?:{messageHandlers?:{perchVoice?:{postMessage(data:unknown):Promise<boolean>}}}}).webkit?.messageHandlers
  if (!nativeHostPort() || !handlers?.perchVoice || signal.aborted) return false
  const port = handlers.perchVoice
  const id = crypto.randomUUID()
  const cancel = () => { void port.postMessage({id,cancel:'yes'}).catch(() => {}) }
  const played = (event:Event) => {
    const value = (event as CustomEvent<{id:string;ratio:number}>).detail
    if (value?.id === id && Number.isFinite(value.ratio)) progress?.(value.ratio)
  }
  if (progress) window.addEventListener('perch-speech-progress',played)
  signal.addEventListener('abort',cancel,{once:true})
  try { return await port.postMessage({id,text}) }
  catch { return false }
  finally {
    signal.removeEventListener('abort',cancel)
    window.removeEventListener('perch-speech-progress',played)
  }
}
function viewForFrame(frame: HeadsetFrame): GlassesView {
  if (frame.playing) return {
    kind:'playing', word:frame.word, size:typeof frame.wordSize === 'number' ? frame.wordSize : undefined, ink:frame.ink,nextWord:frame.nextWord,
  }
  return frame.design ?? {title:frame.word, scope:frame.titles, body:frame.lines?.join(' '), foot:frame.status}
}

const gestures: Record<string, ReaderEventAction> = {
  tap:'toggle', up:'rewind', down:'advance', double:'exit', hold:'assistant',
}

export function attachNativeHost(app: FlowReadApp, port: Port) {
  type Capture = 'take-note' | 'voice-search' | 'assistant'
  const host = window as Window & {
    perchVoiceTurn?: (text:string)=>Promise<boolean>
    perchCaptureResult?: (mode:Capture, encoded:string, hasSamples:boolean)=>Promise<boolean>
    perchPrepareFollowUp?: ()=>boolean
    perchVoiceStatus?: (status:string)=>void
  }
  let running = false
  let direct = false
  let pending = Promise.resolve()
  let frameRevision = 0
  let scrollTail: {command:string;count:number} | undefined
  const encodedImages = new WeakMap<Uint8Array,string>()
  let capture: Capture | undefined
  let latest: HeadsetFrame | undefined

  function scrollsReading() {
    return latest?.design?.kind === 'passage' ||
      (latest?.design?.kind === 'reader' && app.readingAssistant.presenting())
  }

  host.perchVoiceTurn = async text => running && !!text.trim() && app.directVoiceTurn(text)
  host.perchPrepareFollowUp = () => {
    if (!running || !direct || capture || !app.readingAssistant.readyForDirectFollowUp()) return false
    if (!app.readingAssistant.continueDirectCapture(true)) return false
    capture = 'assistant'
    return true
  }
  host.perchVoiceStatus = status => {
    if (!running || !direct) return
    if (status === 'listening') app.readingAssistant.heardSpeech()
    else app.readingAssistant.microphoneError(status)
  }
  host.perchCaptureResult = async (mode, encoded, hasSamples) => {
    if (!running || capture !== mode) return false
    capture = undefined
    if (mode === 'assistant') {
      if (hasSamples) app.readingAssistant.directProcessing()
      else app.readingAssistant.microphoneError('I didn’t hear you. Hold the ring or choose Talk to assistant to try again.')
      return true
    }
    const pcm = Uint8Array.from(atob(encoded), char => char.charCodeAt(0))
    try {
      if (mode === 'take-note') {
        if (pcm.length) await app.appendDictation(pcm)
        await app.finishDictation(pcm.length > 0)
      } else if (pcm.length) {
        await app.finishVoiceSearch(pcm.buffer,new AbortController().signal)
      } else await app.voiceError('No glasses audio received. Try again.')
    } catch {
      if (mode === 'take-note') await app.dictationIssue('Recording interrupted. Check your notebook for saved audio.')
      else await app.voiceError('Could not search by voice. Try again.')
    } finally { pcm.fill(0) }
    return true
  }

  async function frame(value: HeadsetFrame) {
    if (!running) return
    latest = value
    const revision = ++frameRevision
    const composing = performance.now()
    const design = value.design ? {...value.design,jacket:undefined} : undefined
    if (!direct) { port.postMessage({frame:{...value,design}}); return }
    const view = {...viewForFrame(value),keepReaderSlots:true}
    let layout
    try {
      layout = await compose(view,view.selection)
    } catch (error) {
      if (!view.jacket) throw error
      // A failed cover fetch must still leave the book and its actions available.
      layout = await compose({...view,jacket:undefined},view.selection)
    }
    if (!running || !direct || revision !== frameRevision) return
    const parts = layout.parts.flatMap<Record<string,string|number>>(part => {
      if (part.image) {
        let image = encodedImages.get(part.image)
        if (!image) {
          let bytes = ''
          for (let offset = 0; offset < part.image.length; offset += 8192) {
            bytes += String.fromCharCode(...part.image.subarray(offset,offset+8192))
          }
          image = btoa(bytes)
          encodedImages.set(part.image,image)
        }
        return [{id:part.name, x:part.x, y:part.y, w:part.w, h:part.h, image}]
      }
      if (!part.text) return []
      return [{id:part.name,x:part.x,y:part.y,w:part.w,h:part.h,text:part.text}]
    })
    const browsing = value.design?.kind === 'passage' || (!app.readingAssistant.active() &&
      (value.design ? value.design.kind !== 'reader' : !!value.lines) && !value.playing)
    const menu = headsetMenuItems(browsing).map(item => ({id:item.id,label:item.label}))
    const playback = value.playing ? playbackPort() : undefined
    if (playback) {
      const started = performance.now()
      const result = await playback.postMessage({frame:{...value,design},parts,menu})
      const delivered = typeof result==='boolean' ? result : result.ok
      if (revision===frameRevision && running && direct) {
        app.playbackTiming?.({roundTrip:performance.now()-started,composeMs:started-composing,
          ...(typeof result==='object' ? result : {ok:result})})
        if (!delivered) throw new Error('The glasses missed a word.')
      }
    } else port.postMessage({frame:{...value,design}, parts, menu})
  }

  async function startCapture(mode: Capture) {
    if (!direct || capture) return false
    if (mode === 'take-note') {
      await app.prepareDictation()
      await app.dictationListening(false)
    } else if (mode === 'voice-search') {
      await app.startVoiceSearch()
    } else if (!app.openReadingAssistant(true,false,false,true)) {
      return false
    }
    capture = mode
    port.postMessage({capture:mode})
    return true
  }

  async function event(action: ReaderEventAction, fromAssistant = false) {
    if (action === 'assistant' || action === 'take-note' || action === 'voice-search') {
      if (!direct && action === 'assistant') { await app.action('quick-menu'); return true }
      return startCapture(action)
    }
    const assistant = app.readingAssistant
    const visiblePassage = latest?.design?.kind === 'passage'
    const visibleReader = !latest || latest.playing || latest.design?.kind === 'reader'
    if (!fromAssistant && visiblePassage && action === 'toggle' && assistant.active()) assistant.close(false)
    const scrollsPassage = (action === 'rewind' || action === 'advance') && scrollsReading()
    if (!fromAssistant && !visiblePassage && !scrollsPassage && !assistant.choosingBook() && (!assistant.presenting() || visibleReader)) {
      if (await assistant.cardInput(action)) return true
      if (assistant.active()) {
        if (action === 'toggle') { assistant.close(true); return true }
        if (action === 'rewind' || action === 'advance') {
          assistant.scroll(action === 'rewind' ? -1 : 1)
          return true
        }
        assistant.close(false)
        if (action === 'exit') return true
      }
    }
    if (action === 'exit') {
      if (await app.backInLibrary()) return true
      if (direct) {
        await app.action('quick-menu')
        return true
      }
    }
    if (action !== 'cleanup') await app.action(action)
    return true
  }

  async function handle(command: string) {
    if (command === 'direct' || command === 'companion') {
      direct = command === 'direct'
      app.setDirectPlayback?.(direct)
      if (running && latest) await frame(latest)
      return
    }
    if (command === 'start') {
      if (!running) {
        running = true
        app.setHeadsetInput(action => running ? event(action,true) : Promise.resolve(false))
        await app.output(frame)
      }
      return
    }
    if (command === 'cancel-capture' || command === 'stop') {
      if (running) {
        if (capture === 'take-note') await app.finishDictation(false).catch(() => {})
        if (capture === 'voice-search') app.cancelVoiceSearch()
        capture = undefined
        if (command === 'cancel-capture') { app.readingAssistant.close(false); return }
        running = false
        latest = undefined
        app.disconnect()
      }
      return
    }
    if (!running) return
    if (command === 'follow-up-ended') {
      if (capture === 'assistant') {
        capture = undefined
        if (!app.readingAssistant.endDirectFollowUp?.()) app.readingAssistant.close(false)
      }
      return
    }
    if (command === 'back') {
      if (!await app.backInLibrary()) await app.action('quick-menu')
      return
    }
    if (command === 'hold' && !direct) { await app.action('quick-menu'); return }
    const action = command.startsWith('menu:') ? directMenuAction(Number(command.slice(5))) : gestures[command]
    if (action) await event(action)
  }
  window.addEventListener('perch-input', e => {
    const command = (e as CustomEvent<string>).detail
    if (direct && (command === 'up' || command === 'down')) {
      if (scrollTail?.command === command) {
        scrollTail.count++
        return
      }
      const batch = {command,count:1}
      scrollTail = batch
      pending = pending.then(async () => {
        if (scrollTail === batch) scrollTail = undefined
        if (!running || !direct || (capture && (capture !== 'assistant' || (!scrollsReading() && latest?.surface !== 'assistant')))) return
        const direction = command === 'up' ? 'rewind' : 'advance'
        if (batch.count > 1 && await app.scrollBatch(direction,batch.count)) return
        for (let step = 0; step < batch.count; step++) await handle(command)
      }).catch(error => console.warn('Gateway reader scroll',error))
      return
    }
    scrollTail = undefined
    pending = pending.then(() => handle(command)).catch(error => console.warn('Gateway reader input',error))
  })
  port.postMessage({ready:true})
}
