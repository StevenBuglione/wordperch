import {
  CreateStartUpPageContainer, ImageContainerProperty, ImageRawDataUpdate, ImageRawDataUpdateResult,
  MenuContainerProperty, MenuItemProperty, OsEventTypeList, RebuildPageContainer, StartUpPageCreateResult,
  TextContainerProperty, TextContainerUpgrade, waitForEvenAppBridge, DeviceConnectType, type EvenHubEvent,
} from '@evenrealities/even_hub_sdk'
import { compose,nativeDisplay } from './glasses-layout'
import { pxTruncate } from '@evenrealities/pretext'
import { centerGlassesText } from './display'
import { actionForEvenHubEvent, headsetMenuItems, type ReaderEventAction } from './events'
import type { FlowReadApp, HeadsetFrame } from './app'
import { createDictation } from './dictation'
import { createVoiceSearch } from './voice-search'
import { createAssistantMic } from './assistant-mic'
import { APP_VERSION } from './version'
import { wordImageBounds, wordImageRenderer, type WordSize } from './word-image'

const centeredLines = (text: string) => text.split('\n').map(centerGlassesText).join('\n')
const browseLines = (lines: string[]) => lines.map(line => pxTruncate(line, 523)).join('\n')
type PageMode = 'word' | 'browse' | 'passage' | WordSize
const modeFor = (frame: HeadsetFrame): PageMode => frame.passage ? 'passage' : frame.lines ? 'browse' : frame.wordSize ?? 'word'

function visibleFrame(frame: HeadsetFrame): HeadsetFrame {
  if (!frame.playing) return frame
  return {word:frame.word, wordSize:frame.wordSize, ink:frame.ink, nextWord:frame.nextWord, status:'', playing:true}
}

async function displayCall<T>(operation: Promise<T>): Promise<T> {
  let timeout: number | undefined
  try {
    return await Promise.race([operation, new Promise<never>((_, reject) => {
      timeout = window.setTimeout(() => reject(new Error('The glasses did not answer in time')), 2500)
    })])
  } finally {
    if (timeout !== undefined) window.clearTimeout(timeout)
  }
}

export async function connectGlasses(app: FlowReadApp) {
  app.trace?.('glasses.bridge-start')
  const bridge = await waitForEvenAppBridge()
  app.trace?.('glasses.bridge-ready')
  const mic = createAssistantMic(bridge,app)
  const releaseMic = () => {
    app.readingAssistant.suspend?.(false)
    void mic.exclusive(false).catch(() => {})
  }
  const voice = createVoiceSearch(bridge, app, releaseMic)
  const dictation = createDictation(bridge, app, releaseMic)
  let micHeartbeat: number | undefined
  const refreshMic = () => {
    if (connected && (app.voicePreference().wake || app.readingAssistant.active())) {
      micHeartbeat ??= window.setInterval(() => { void mic.refresh().catch(() => {}) },2700)
    } else if (micHeartbeat !== undefined) {
      window.clearInterval(micHeartbeat)
      micHeartbeat = undefined
    }
    void mic.refresh().catch(() => {})
  }
  const menuFor = (browsing: boolean) => new MenuContainerProperty({menuItems:headsetMenuItems(browsing).map(item => new MenuItemProperty({itemName:item.label,itemID:item.id}))})
  const readingMenu = menuFor(false)
  const browsingMenu = menuFor(true)
  let last: HeadsetFrame = {word: `Wordperch ${APP_VERSION}`, status: 'Preparing to resume'}
  const renderDesign=nativeDisplay(bridge,readingMenu,true,displayCall)
  let onDesign=false
  let onReaderDesign=false
  let mode: PageMode = 'word'
  let pending = Promise.resolve()
  let pendingInput = Promise.resolve()
  let connected = true
  let connection = 0
  let lastToggle = -Infinity
  let lastStatus = ''
  let lastTitles = ''
  let lastWord = ''
  let wordOnly = false
  let imageReady = false
  let displayFailed = false
  let sizedRenderer: {size: WordSize; ink:number; render: ReturnType<typeof wordImageRenderer>} | undefined

  function page(next: PageMode, frame: HeadsetFrame) {
    const wide = next === 'browse'
    const menu = wide && !app.readingAssistant.active() ? browsingMenu : readingMenu
    if (next === 'passage') {
      const text = (id: number, name: string, x: number, y: number, width: number, height: number, content: string, color: number) =>
        new TextContainerProperty({containerID:id, containerName:name, xPosition:x, yPosition:y, width, height, content,
          isEventCapture:id === 1 ? 1 : 0, textColor:color, zOrderIndex:id - 1})
      return {containerTotalNum:4, textObject:[
        text(1,'word',0,108,576,52,centerGlassesText(frame.word),4),
        text(2,'status',0,247,576,38,centeredLines(frame.status),2),
        text(3,'before',26,17,524,78,frame.passage!.before,2),
        text(4,'after',26,165,524,76,frame.passage!.after,2),
      ],menuObject:menu}
    }
    const style = typeof next === 'number' ? wordImageBounds(next) : undefined
    return {
      containerTotalNum: style ? 4 : 3,
      textObject: [
        new TextContainerProperty({containerID: 1, containerName: 'word', xPosition: 0, yPosition: wide ? 10 : 130,
          width: 576, height: 60, content: style ? ' ' : centerGlassesText(frame.word),
          isEventCapture: 1, textColor: frame.ink ?? 4, zOrderIndex: 0}),
        new TextContainerProperty({containerID: 2, containerName: 'status', xPosition: 0, yPosition: wide ? 239 : 206,
          width: 576, height: wide ? 42 : 75, content: centeredLines(frame.status),
          isEventCapture: 0, textColor: 2, zOrderIndex: 2}),
        ...(wide ? [new TextContainerProperty({containerID: 4, containerName: 'browse', xPosition: 24, yPosition: 70,
          width: 528, height: 160, content: browseLines(frame.lines ?? []),
          isEventCapture: 0, textColor: 4, zOrderIndex: 3})] : [new TextContainerProperty({
          containerID: 5, containerName: 'titles', xPosition: 0, yPosition: 8,
          width: 576, height: 82, content: centeredLines(frame.titles ?? ''), isEventCapture: 0, textColor: 2, zOrderIndex: 3,
        })]),
      ],
      imageObject: style ? [new ImageContainerProperty({containerID: 3, containerName: 'focus',
        xPosition: style.x, yPosition: style.y, width: style.width, height: style.height, zOrderIndex: 1})] : [],
      menuObject: menu,
    }
  }

  let started = false
  const attached = app.output(frame => {
    if (started) return enqueue(frame)
    last = visibleFrame(frame)
    return Promise.resolve()
  })
  const initialFrame = last
  const initialMode = modeFor(initialFrame)
  const result = await displayCall(bridge.createStartUpPageContainer(new CreateStartUpPageContainer(page(initialMode, initialFrame))))
  app.trace?.('display.initial',{accepted:result === StartUpPageCreateResult.success,mode:initialMode})
  if (result !== StartUpPageCreateResult.success && !await displayCall(bridge.rebuildPageContainer(new RebuildPageContainer(page(initialMode,initialFrame))))) throw new Error('The glasses display is unavailable')
  mode = initialMode
  wordOnly = Boolean(initialFrame.playing)
  lastStatus = initialFrame.status
  lastTitles = initialFrame.titles ?? ''

  async function layout(next: PageMode, frame: HeadsetFrame) {
    const accepted = await displayCall(bridge.rebuildPageContainer(new RebuildPageContainer(page(next, frame))))
    if (!accepted) throw new Error('The glasses could not switch display modes')
    mode = next
    wordOnly = Boolean(frame.playing)
    imageReady = false
    lastWord = frame.word
    lastStatus = frame.status
    lastTitles = frame.titles ?? ''
  }

  async function nativeWord(word: string, ink=4) {
    const accepted = await displayCall(bridge.textContainerUpgrade(new TextContainerUpgrade({
      containerID: 1, containerName: 'word', content: centerGlassesText(word), textColor: ink,
    })))
    if (!accepted) throw new Error('Glasses missed a text update')
  }

  async function styledWord(frame: HeadsetFrame, size: WordSize, generation: number) {
    const ink=frame.ink??4
    if (sizedRenderer?.size !== size || sizedRenderer.ink!==ink) sizedRenderer = {size, ink, render: wordImageRenderer(size,ink)}
    const {render} = sizedRenderer
    const update = new ImageRawDataUpdate({
      containerID: 3, containerName: 'focus', imageData: render(frame.word),
    })
    const sending = displayCall(bridge.updateImageRawData(update))
    // Prepare the next word while the phone sends this one to the glasses.
    if (frame.nextWord) {
      try { render(frame.nextWord) } catch { /* Retry encoding when that word is due. */ }
    }
    let result = await sending
    if (!imageReady && result === ImageRawDataUpdateResult.sendFailed) {
      // A newly created image container may miss its first update.
      await new Promise(resolve => window.setTimeout(resolve, 100))
      if (connected && generation === connection) result = await displayCall(bridge.updateImageRawData(update))
    }
    imageReady = result === ImageRawDataUpdateResult.success
    return result
  }

  async function updateDetails(id: number, name: string, current: string, next: string) {
    if (current === next) return
    if (!next && current) {
      await displayCall(bridge.textContainerUpgrade(new TextContainerUpgrade({
        containerID: id, containerName: name, content: centeredLines(current), textColor: 1,
      })))
    }
    const accepted = await displayCall(bridge.textContainerUpgrade(new TextContainerUpgrade({
      containerID: id, containerName: name, content: centeredLines(next), textColor: 2,
    })))
    if (!accepted) throw new Error('Glasses missed a reading details update')
  }

  function enqueue(frame: HeadsetFrame, rebuild = false) {
    frame = visibleFrame(frame)
    last = frame
    refreshMic()
    const generation = connection
    const queuedAt = performance.now()
    const operation = pending.catch(() => {}).then(async () => {
      if (!connected || generation !== connection || Boolean(frame.playing) !== Boolean(last.playing) || ((frame.design || frame.transfer) && last !== frame)) return
      const design = frame.playing && onReaderDesign
        ? {kind:'playing' as const,word:frame.word,size:frame.wordSize,ink:frame.ink,nextWord:frame.nextWord,keepReaderSlots:true}
        : frame.design
      if(design){
        try{
          const layout=await compose({...design,keepReaderSlots:design.kind==='reader'||design.kind==='playing'},design.selection)
          if(!connected || generation!==connection || last!==frame)return
          const reader = design.kind==='reader'||design.kind==='playing'
          const menu=reader || (design.kind!=='passage' && app.readingAssistant.active()) ? readingMenu : browsingMenu
          try {
            await renderDesign(layout,menu,!onDesign||rebuild)
          } catch (error) {
            if (!design.jacket) throw error
            if (last!==frame) return
            await renderDesign(await compose({...design,jacket:undefined},design.selection),menu,true)
          }
          onReaderDesign=reader
          onDesign=true;wordOnly=false;imageReady=false
          if (displayFailed) app.reportDisplayError()
          displayFailed=false
          if (!frame.playing) app.trace?.('display.accepted',{mode:design.kind||'menu',duration:Math.round(performance.now()-queuedAt)})
          return
        }catch(error){
          if (!connected || generation!==connection || last!==frame) return
          onReaderDesign=false
          if (frame.playing) {
            displayFailed=true
            app.reportDisplayError('displayUpdateFailed')
            throw error
          }
          app.trace?.('display.fallback',{mode:design.kind||'menu'})
          rebuild=true
        }
      }
      if(onDesign){rebuild=true;onDesign=false;onReaderDesign=false}
      const next = modeFor(frame)
      const keepsWord = frame.assistantStatus && lastWord === frame.word && !frame.nextWord
      let failure = 'displayUpdateFailed'
      const interesting = rebuild || mode !== next || lastStatus !== frame.status
      const start = interesting ? performance.now() : 0
      try {
        const fresh = rebuild || mode !== next || (frame.playing && !wordOnly)
        if (fresh) await layout(next, frame)
        if (typeof next === 'number' && (!imageReady || !keepsWord)) {
          const result = await styledWord(frame, next, generation)
          if (result !== ImageRawDataUpdateResult.success) {
            failure = result
            throw new Error('Glasses missed a styled word update')
          }
          lastWord = frame.word
        } else if (typeof next !== 'number' && !fresh) {
          if (!keepsWord) await nativeWord(frame.word,frame.ink)
          lastWord = frame.word
          if (next === 'passage') {
            for (const [id,name,content] of [[3,'before',frame.passage!.before],[4,'after',frame.passage!.after]] as const) {
              const accepted = await displayCall(bridge.textContainerUpgrade(new TextContainerUpgrade({
                containerID:id, containerName:name, content:content || ' ', textColor:2})))
              if (!accepted) throw new Error('Glasses missed a passage update')
            }
          }
          if (next === 'browse') {
            const accepted = await displayCall(bridge.textContainerUpgrade(new TextContainerUpgrade({containerID: 4, containerName: 'browse',
              content: browseLines(frame.lines ?? []), textColor: 4})))
            if (!accepted) throw new Error('Glasses missed a library update')
          }
        }
        wordOnly = Boolean(frame.playing)
        failure = 'statusUpdateFailed'
        await updateDetails(2, 'status', lastStatus, frame.status)
        lastStatus = frame.status
        if (next !== 'browse' && next !== 'passage') {
          const titles = frame.titles ?? ''
          failure = 'titleUpdateFailed'
          await updateDetails(5, 'titles', lastTitles, titles)
          lastTitles = titles
        }
        if (displayFailed) app.reportDisplayError()
        displayFailed = false
        if (interesting) app.trace?.('display.accepted',{mode:next,duration:Math.round(performance.now()-start)})
      } catch (error) {
        if (!connected || generation !== connection) return
        app.trace?.('display.failed',{mode:next,reason:failure})
        if (typeof next === 'number') {
          const status = displayFailed ? 'Display paused\nTap to retry · Reopen if it repeats' : 'Display paused · Tap to retry'
          displayFailed = true
          app.reportDisplayError(failure)
          // Keep the styled word and its image container alive for the next tap.
          await updateDetails(2, 'status', lastStatus, status).then(() => { lastStatus = status }, () => {})
          throw error
        }
        // A full page refresh restores the current state if an incremental update was lost.
        await layout(next, frame)
      }
    })
    pending = operation
    return operation
  }

  async function event(action: ReaderEventAction, fromAssistant = false) {
    if (action === 'cleanup') {
      connected = false
      connection += 1
      mic.status(false)
      refreshMic()
      if (dictation.active()) await dictation.finish()
      await voice.cancel()
      app.disconnect()
      return
    }
    if (!connected) return
    if (dictation.active()) {
      if (action === 'toggle' || action === 'take-note' || action === 'exit') await dictation.finish()
      return
    }
    if (voice.active() && action === 'toggle') {void voice.finish().catch(() => {});return}
    if (action === 'assistant') {
      if (voice.active()) await voice.cancel()
      if (app.readingAssistant.active()) app.readingAssistant.close(false)
      else app.openReadingAssistant(true)
      refreshMic()
      return
    }
    if (fromAssistant && (action === 'take-note' || action === 'voice-search')) app.readingAssistant.suspend?.(true)
    if (fromAssistant && action === 'exit') app.readingAssistant.close(false)
    if (!fromAssistant && action === 'toggle' && app.readingAssistant.active() && app.readingAssistant.interruptReply()) return
    if (!fromAssistant && last.design?.kind === 'passage' && (action === 'rewind' || action === 'advance' || action === 'toggle')) {
      if (action === 'toggle' && app.readingAssistant.active()) app.readingAssistant.close(false)
      await app.action(action)
      return
    }
    if (!fromAssistant && app.readingAssistant.choosingBook?.() && (action === 'rewind' || action === 'advance' || action === 'toggle')) {
      await app.action(action)
      return
    }
    if (!fromAssistant && app.readingAssistant.cardInput && await app.readingAssistant.cardInput(action)) return
    if (!fromAssistant && app.readingAssistant.active() && app.readingAssistant.presenting()) {
      if (action === 'toggle' && (mic.finish(false) || app.readingAssistant.waitingForSpeech?.())) return
      app.readingAssistant.close(false)
    } else if (!fromAssistant && app.readingAssistant.active()) {
      if (action === 'toggle') {
        if (!mic.finish(true)) app.readingAssistant.close(true)
        return
      }
      if (action === 'rewind' || action === 'advance') {
        app.readingAssistant.scroll(action === 'rewind' ? -1 : 1)
        return
      }
      app.readingAssistant.close(false)
      if (action === 'exit') return
    }
    if (action === 'take-note') {
      if (voice.active()) await voice.cancel()
      await mic.exclusive(true)
      await dictation.start(fromAssistant)
      return
    }
    if (action === 'voice-search') {
      if (voice.active()) void voice.finish().catch(() => {})
      else { await mic.exclusive(true); await voice.start() }
      return
    }
    if (voice.active()) {
      if (action === 'rewind' || action === 'advance') return
      await voice.cancel()
    }
    if (action === 'exit' && await app.backInLibrary()) return
    await app.action(action)
    if (action === 'exit') await bridge.shutDownPageContainer(1)
  }
  let scrollTail:{direction:'advance'|'rewind';count:number}|undefined
  app.setHeadsetInput?.(async action => {
    scrollTail=undefined
    if (!connected) return false
    const result = pendingInput.catch(() => {}).then(() => event(action,true))
    pendingInput = result
    await result
    return true
  })
  bridge.onEvenHubEvent((input: EvenHubEvent) => {
    if (input.audioEvent) {
      if (dictation.active()) dictation.receive(input.audioEvent)
      else if (voice.active()) voice.receive(input.audioEvent)
      else mic.receive(input.audioEvent)
      return
    }
    if (input.sysEvent?.eventType === OsEventTypeList.FOREGROUND_ENTER_EVENT && connected) {
      app.trace?.('glasses.foreground')
      if (!displayFailed) void enqueue(last).catch(() => {})
      app.reconnectNetwork()
      mic.status(true)
      refreshMic()
      return
    }
    const action = actionForEvenHubEvent(input)
    if (!action) return
    if (action === 'toggle') {
      const now = performance.now()
      if (now - lastToggle < 160) return
      lastToggle = now
    }
    app.trace?.('ring.input',{action})
    if(action==='cleanup'){
      const type=input.sysEvent?.eventType ?? input.textEvent?.eventType ?? input.listEvent?.eventType
      app.trace?.('glasses.exit',{reason:type===OsEventTypeList.ABNORMAL_EXIT_EVENT?'abnormal':'system'})
      scrollTail=undefined
      void event(action).catch(()=>{})
      return
    }
    if(action==='advance'||action==='rewind'){
      if(scrollTail?.direction===action){scrollTail.count++;return}
      const batch={direction:action,count:1}
      scrollTail=batch
      const generation=connection
      pendingInput=pendingInput.catch(()=>{}).then(async()=>{
        if(scrollTail===batch)scrollTail=undefined
        if(!connected || generation!==connection)return
        if(batch.count>1 && !dictation.active() && !voice.active() && await app.scrollBatch?.(action,batch.count))return
        for(let i=0;i<batch.count && connected && generation===connection;i++)await event(action)
      })
    }else{
      scrollTail=undefined
      const generation=connection
      pendingInput=pendingInput.catch(()=>{}).then(()=>{if(generation===connection)return event(action)})
    }
    void pendingInput.catch(() => {})
  })
  bridge.onDeviceStatusChanged(status => {
    app.trace?.('glasses.device-status',{status:status.connectType})
    if (status.connectType === DeviceConnectType.Disconnected || status.connectType === DeviceConnectType.ConnectionFailed) {
      connected = false
      connection += 1
      mic.status(false)
      refreshMic()
      if (dictation.active()) void dictation.finish().catch(() => {})
      void voice.cancel()
      app.disconnect()
    } else if (status.connectType === DeviceConnectType.Connected && !connected) {
      connected = true
      connection += 1
      mic.status(true)
      let first = true
      void app.output(frame => {
        const rebuild = first
        first = false
        return enqueue(frame, rebuild)
      }).catch(() => {})
    }
  })
  app.onVoicePreferenceChange(refreshMic)
  mic.status(true)
  started = true
  if (last !== initialFrame || initialFrame.design || typeof initialMode === 'number') await enqueue(last).catch(() => {})
  await attached
}
