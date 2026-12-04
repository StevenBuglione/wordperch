import { OsEventTypeList, type EvenHubEvent } from '@evenrealities/even_hub_sdk'

export type ReaderEventAction =
  'toggle' | 'rewind' | 'advance' | 'chapters' | 'library' | 'recent' | 'downloaded' |
  'pace-test' | 'browse' | 'resume-book' | 'reading-speed' | 'text-size' | 'voice-search' | 'pause' | 'exit' | 'cleanup'

const MENU_ACTIONS: Record<number, ReaderEventAction> = {
  1: 'reading-speed',
  3: 'chapters',
  4: 'library',
  5: 'text-size',
  6: 'recent',
  7: 'downloaded',
  8: 'browse',
  9: 'resume-book',
  10: 'voice-search',
  11: 'pace-test',
}

export function actionForEvenHubEvent(event: EvenHubEvent): ReaderEventAction | null {
  const menuItemID = event.menuItemClickEvent?.itemID
  if (menuItemID !== undefined) return MENU_ACTIONS[menuItemID] ?? null
  const events = [event.sysEvent, event.textEvent, event.listEvent]
    .filter(envelope => envelope != null)
    .map(envelope => envelope.eventType ?? OsEventTypeList.CLICK_EVENT)
  if (events.includes(OsEventTypeList.SYSTEM_EXIT_EVENT) || events.includes(OsEventTypeList.ABNORMAL_EXIT_EVENT)) return 'cleanup'
  if (events.includes(OsEventTypeList.DOUBLE_CLICK_EVENT)) return 'exit'
  if (events.includes(OsEventTypeList.SCROLL_TOP_EVENT)) return 'rewind'
  if (events.includes(OsEventTypeList.SCROLL_BOTTOM_EVENT)) return 'advance'
  if (events.includes(OsEventTypeList.CLICK_EVENT)) return 'toggle'
  return null
}
