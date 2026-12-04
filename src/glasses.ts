import {
  CreateStartUpPageContainer, ImageContainerProperty, ImageRawDataUpdate, ImageRawDataUpdateResult,
  MenuContainerProperty, MenuItemProperty, OsEventTypeList, RebuildPageContainer, StartUpPageCreateResult,
  TextContainerProperty, TextContainerUpgrade, waitForEvenAppBridge, DeviceConnectType, type EvenHubEvent,
} from '@evenrealities/even_hub_sdk'
import { pxTruncate } from '@evenrealities/pretext'
import { centerGlassesText } from './display'
import { actionForEvenHubEvent, type ReaderEventAction } from './events'
import type { FlowReadApp, HeadsetFrame } from './app'
import { createVoiceSearch } from './voice-search'
import { APP_VERSION } from './version'
import { wordImageBounds, wordImageRenderer, type WordSize } from './word-image'

const centeredLines = (text: string) => text.split('\n').map(centerGlassesText).join('\n')
const browseLines = (lines: string[]) => lines.map(line => pxTruncate(line, 523)).join('\n')
type PageMode = 'word' | 'browse' | WordSize
const modeFor = (frame: HeadsetFrame): PageMode => frame.lines ? 'browse' : frame.wordSize ?? 'word'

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
  const bridge = await waitForEvenAppBridge()
  const voice = createVoiceSearch(bridge, app)
  const menu = new MenuContainerProperty({menuItems: [
    new MenuItemProperty({itemName: 'Search by voice', itemID: 10}),
    new MenuItemProperty({itemName: 'Reading speed', itemID: 1}),
    new MenuItemProperty({itemName: 'Text size', itemID: 5}),
    new MenuItemProperty({itemName: '505 WPM test', itemID: 11}),
    new MenuItemProperty({itemName: 'Contents', itemID: 3}),
    new MenuItemProperty({itemName: 'Library', itemID: 4}),
    new MenuItemProperty({itemName: 'History', itemID: 6}),
    new MenuItemProperty({itemName: 'Downloaded', itemID: 7}),
    new MenuItemProperty({itemName: 'Browse words', itemID: 8}),
    new MenuItemProperty({itemName: 'Back to book', itemID: 9}),
  ]})
  let last: HeadsetFrame = {word: `Wordperch ${APP_VERSION}`, status: 'Preparing to resume'}
  let mode: PageMode = 'word'
  let pending = Promise.resolve()
  let pendingInput = Promise.resolve()
  let connected = true
  let connection = 0
  let lastToggle = -Infinity
  let lastStatus = ''
  let lastTitles = ''
  let imageReady = false
  let displayFailed = false
  let sizedRenderer: {size: WordSize; render: ReturnType<typeof wordImageRenderer>} | undefined

  function page(next: PageMode, frame: HeadsetFrame) {
    const wide = next === 'browse'
    const style = typeof next === 'number' ? wordImageBounds(next) : undefined
    return {
      containerTotalNum: style ? 4 : 3,
      textObject: [
        new TextContainerProperty({containerID: 1, containerName: 'word', xPosition: 0, yPosition: wide ? 10 : 116,
          width: 576, height: 60, content: style ? ' ' : centerGlassesText(frame.word),
          isEventCapture: 1, textColor: 4, zOrderIndex: 0}),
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
    last = frame
    return Promise.resolve()
  })
  const initialFrame = last
  const initialMode = modeFor(initialFrame)
  const result = await displayCall(bridge.createStartUpPageContainer(new CreateStartUpPageContainer(page(initialMode, initialFrame))))
  if (result !== StartUpPageCreateResult.success) throw new Error('The glasses display is unavailable')
  mode = initialMode
  lastStatus = initialFrame.status
  lastTitles = initialFrame.titles ?? ''

  async function layout(next: PageMode, frame: HeadsetFrame) {
    const accepted = await displayCall(bridge.rebuildPageContainer(new RebuildPageContainer(page(next, frame))))
    if (!accepted) throw new Error('The glasses could not switch display modes')
    mode = next
    imageReady = false
    lastStatus = frame.status
    lastTitles = frame.titles ?? ''
  }

  async function nativeWord(word: string) {
    const accepted = await displayCall(bridge.textContainerUpgrade(new TextContainerUpgrade({
      containerID: 1, containerName: 'word', content: centerGlassesText(word), textColor: 4,
    })))
    if (!accepted) throw new Error('Glasses missed a text update')
  }

  async function styledWord(frame: HeadsetFrame, size: WordSize, generation: number) {
    if (sizedRenderer?.size !== size) sizedRenderer = {size, render: wordImageRenderer(size)}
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
    last = frame
    const generation = connection
    const operation = pending.catch(() => {}).then(async () => {
      if (!connected || generation !== connection) return
      const next = modeFor(frame)
      let failure = 'displayUpdateFailed'
      try {
        const fresh = rebuild || mode !== next
        if (fresh) await layout(next, frame)
        if (typeof next === 'number') {
          const result = await styledWord(frame, next, generation)
          if (result !== ImageRawDataUpdateResult.success) {
            failure = result
            throw new Error('Glasses missed a styled word update')
          }
        } else if (!fresh) {
          await nativeWord(frame.word)
          if (next === 'browse') {
            const accepted = await displayCall(bridge.textContainerUpgrade(new TextContainerUpgrade({containerID: 4, containerName: 'browse',
              content: browseLines(frame.lines ?? []), textColor: 4})))
            if (!accepted) throw new Error('Glasses missed a library update')
          }
        }
        await updateDetails(2, 'status', lastStatus, frame.status)
        lastStatus = frame.status
        if (next !== 'browse') {
          const titles = frame.titles ?? ''
          await updateDetails(5, 'titles', lastTitles, titles)
          lastTitles = titles
        }
        if (displayFailed) app.reportDisplayError()
        displayFailed = false
      } catch (error) {
        if (!connected || generation !== connection) return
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

  async function event(action: ReaderEventAction) {
    if (action === 'cleanup') {
      connected = false
      connection += 1
      await voice.cancel()
      app.disconnect()
      return
    }
    if (!connected) return
    if (action === 'voice-search') {
      if (voice.active()) void voice.finish().catch(() => {})
      else await voice.start()
      return
    }
    if (voice.active()) {
      if (action === 'toggle') { void voice.finish().catch(() => {}); return }
      if (action === 'rewind' || action === 'advance') return
      await voice.cancel()
    }
    await app.action(action)
    if (action === 'exit') await bridge.shutDownPageContainer(1)
  }
  bridge.onEvenHubEvent((input: EvenHubEvent) => {
    if (input.audioEvent) { voice.receive(input.audioEvent); return }
    if (input.sysEvent?.eventType === OsEventTypeList.FOREGROUND_ENTER_EVENT && connected) {
      if (!displayFailed && !app.paceTestRunning()) void enqueue(last).catch(() => {})
      app.reconnectNetwork()
      return
    }
    const action = actionForEvenHubEvent(input)
    if (!action) return
    if (action === 'toggle') {
      const now = performance.now()
      if (now - lastToggle < 160) return
      lastToggle = now
    }
    pendingInput = pendingInput.catch(() => {}).then(() => event(action))
    void pendingInput.catch(() => {})
  })
  bridge.onDeviceStatusChanged(status => {
    if (status.connectType === DeviceConnectType.Disconnected || status.connectType === DeviceConnectType.ConnectionFailed) {
      connected = false
      connection += 1
      void voice.cancel()
      app.disconnect()
    } else if (status.connectType === DeviceConnectType.Connected && !connected) {
      connected = true
      connection += 1
      let first = true
      void app.output(frame => {
        const rebuild = first
        first = false
        return enqueue(frame, rebuild)
      }).catch(() => {})
    }
  })
  started = true
  if (last !== initialFrame || typeof initialMode === 'number') await enqueue(last).catch(() => {})
  await attached
}
