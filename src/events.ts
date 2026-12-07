import { OsEventTypeList, type EvenHubEvent } from '@evenrealities/even_hub_sdk'

export type ReaderEventAction =
  'toggle' | 'rewind' | 'advance' | 'chapters' | 'library' | 'recent' | 'downloaded' |
  'take-note' | 'notebook' | 'quiz' | 'browse' | 'resume-book' | 'quick-menu' | 'reading-speed' | 'text-size' | 'voice-search' | 'assistant' | 'pause' | 'exit' | 'cleanup'

export const HEADSET_MENU = [
  {id:15,label:'Quick actions',action:'quick-menu'},
  {id:14,label:'Talk to assistant',action:'assistant'},
  {id:10,label:'Search by voice',action:'voice-search'},
  {id:1,label:'Reading speed',action:'reading-speed'},
  {id:5,label:'Text size',action:'text-size'},
  {id:3,label:'Contents',action:'chapters'},
  {id:4,label:'Library',action:'library'},
  {id:11,label:'Dictate note',action:'take-note'},
  {id:12,label:'Notebook',action:'notebook'},
  {id:13,label:'Chapter quiz',action:'quiz'},
  {id:8,label:'Browse words',action:'browse',readingOnly:true},
  {id:9,label:'Back to book',action:'resume-book',browsingOnly:true},
] as const satisfies ReadonlyArray<{id:number;label:string;action:ReaderEventAction;readingOnly?:true;browsingOnly?:true}>

export function headsetMenuItems(browsing: boolean) {
  return HEADSET_MENU.filter(item =>
    item.action === 'quick-menu' || item.action === 'assistant' ||
    item.action === (browsing ? 'resume-book' : 'library'))
}

export function directMenuAction(id: number) {
  return HEADSET_MENU.find(item => item.id === id)?.action
}

const MENU_ACTIONS: Record<number,ReaderEventAction> = {
  ...Object.fromEntries(HEADSET_MENU.map(item => [item.id,item.action])), 6:'recent', 7:'downloaded',
}

export function actionForEvenHubEvent(event: EvenHubEvent): ReaderEventAction | null {
  const menuItemID = event.menuItemClickEvent?.itemID
  if (menuItemID !== undefined) return MENU_ACTIONS[menuItemID] ?? null
  const events = [event.sysEvent, event.textEvent, event.listEvent]
    .filter(envelope => envelope != null)
    .map(envelope => envelope.eventType ?? OsEventTypeList.CLICK_EVENT)
  if (events.includes(OsEventTypeList.SYSTEM_EXIT_EVENT) || events.includes(OsEventTypeList.ABNORMAL_EXIT_EVENT)) return 'cleanup'
  if (event.sysEvent?.eventType === OsEventTypeList.LONG_PRESS_EVENT &&
      (event.sysEvent.eventSource === undefined || event.sysEvent.eventSource === 2)) return 'assistant'
  if (events.includes(OsEventTypeList.DOUBLE_CLICK_EVENT)) return 'exit'
  if (events.includes(OsEventTypeList.SCROLL_TOP_EVENT)) return 'rewind'
  if (events.includes(OsEventTypeList.SCROLL_BOTTOM_EVENT)) return 'advance'
  if (events.includes(OsEventTypeList.CLICK_EVENT)) return 'toggle'
  return null
}
