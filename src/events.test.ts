import { OsEventTypeList, type EvenHubEvent } from '@evenrealities/even_hub_sdk'
import { describe, expect, it } from 'vitest'
import { actionForEvenHubEvent, HEADSET_MENU } from './events'

describe('EvenHub input mapping', () => {
  it('treats a missing eventType inside a real envelope as a single tap', () => {
    expect(actionForEvenHubEvent({ sysEvent: {} } as EvenHubEvent)).toBe('toggle')
    expect(actionForEvenHubEvent({})).toBeNull()
  })

  it('maps scrolling and double tap to reader controls', () => {
    expect(actionForEvenHubEvent({ textEvent: { eventType: OsEventTypeList.SCROLL_TOP_EVENT } } as EvenHubEvent)).toBe('rewind')
    expect(actionForEvenHubEvent({ textEvent: { eventType: OsEventTypeList.SCROLL_BOTTOM_EVENT } } as EvenHubEvent)).toBe('advance')
    expect(actionForEvenHubEvent({ sysEvent: { eventType: OsEventTypeList.DOUBLE_CLICK_EVENT } } as EvenHubEvent)).toBe('exit')
  })

  it('routes menu actions without toggling on lifecycle events', () => {
    expect(actionForEvenHubEvent({ sysEvent: { eventType: OsEventTypeList.FOREGROUND_ENTER_EVENT } } as EvenHubEvent)).toBeNull()
    expect(actionForEvenHubEvent({ menuItemClickEvent: { itemID: 1 } } as EvenHubEvent)).toBe('reading-speed')
    expect(actionForEvenHubEvent({ menuItemClickEvent: { itemID: 5 } } as EvenHubEvent)).toBe('text-size')
    expect(actionForEvenHubEvent({ menuItemClickEvent: { itemID: 3 } } as EvenHubEvent)).toBe('chapters')
    expect(actionForEvenHubEvent({ menuItemClickEvent: { itemID: 4 } } as EvenHubEvent)).toBe('library')
    expect(actionForEvenHubEvent({ menuItemClickEvent: { itemID: 11 } } as EvenHubEvent)).toBe('take-note')
    expect(actionForEvenHubEvent({ menuItemClickEvent: { itemID: 12 } } as EvenHubEvent)).toBe('notebook')
    expect(actionForEvenHubEvent({ menuItemClickEvent: { itemID: 13 } } as EvenHubEvent)).toBe('quiz')
    expect(actionForEvenHubEvent({ menuItemClickEvent: { itemID: 10 } } as EvenHubEvent)).toBe('voice-search')
    expect(actionForEvenHubEvent({ sysEvent: { eventType: OsEventTypeList.SYSTEM_EXIT_EVENT } } as EvenHubEvent)).toBe('cleanup')
  })

  it('maps each visible glasses menu item to the action shared with the assistant', () => {
    for (const item of HEADSET_MENU) {
      expect(actionForEvenHubEvent({menuItemClickEvent:{itemID:item.id}} as EvenHubEvent)).toBe(item.action)
    }
  })
})
