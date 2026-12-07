import {MenuContainerProperty,MenuItemProperty,waitForEvenAppBridge} from '@evenrealities/even_hub_sdk'
import type {FlowReadApp,HeadsetFrame} from '../../src/app'
import {actionForEvenHubEvent} from '../../src/events'
import {nativeDisplay,type Layout} from '../../src/glasses-layout'
import {attachNativeHost} from '../../src/perch-host'

type NativeFrame = {
  parts?: {id:string;x:number;y:number;w:number;h:number;text?:string;image?:string}[]
  menu?: {id:number;label:string}[]
}

const status = document.querySelector('#status')!
const signal = (command:string) => window.dispatchEvent(new CustomEvent('perch-input',{detail:command}))

async function run() {
  const bridge = await waitForEvenAppBridge()
  const menus = new Map<string,MenuContainerProperty>()
  const render = nativeDisplay(bridge,new MenuContainerProperty({}))
  const choices = ['By Title','By Author','By Genre','Recent','Downloaded']
  let draw: (frame: HeadsetFrame) => Promise<void>
  let selection = 0
  let pending = Promise.resolve()
  const app = {
    output: async (callback: typeof draw) => { draw=callback; await reading() },
    setHeadsetInput: () => {},
    readingAssistant: {active: () => false, choosingBook: () => false, presenting: () => false, cardInput: async () => false},
    action: async (action:string) => {
      if (action === 'library') { selection = 0; await library() }
      if (action === 'resume-book') await reading()
      if (action === 'quick-menu') await draw({word:'Quick actions',status:'Tap to choose',design:{title:'Quick actions',
        options:[{label:'Reading speed'},{label:'Text size'},{label:'Perch apps'}]}})
      if (action === 'advance' || action === 'rewind') await advance(action,1)
      if (action === 'toggle') await draw({word:'sandworm',playing:true,wordSize:56,status:''})
    },
    scrollBatch: advance,
  } as unknown as FlowReadApp

  function reading() {
    return draw({word:'sandworm',status:'Paused',design:{kind:'reader',scope:'Dune',title:'Chapter 2',
      word:'sandworm',size:56,meter:'Chapter 20% · 2 min',bookMeter:'Book 10% · 4 hr',foot:'350 WPM'}})
  }
  function library() {
    return draw({word:'Library',status:'Tap to choose',design:{kind:'menu',title:'Library',
      options:choices.map(label=>({label})),selection}})
  }
  async function advance(direction:string, count:number) {
    selection = Math.max(0,Math.min(choices.length-1,selection+(direction==='advance' ? count : -count)))
    await library()
    return true
  }

  attachNativeHost(app,{postMessage(value) {
    const {parts,menu} = value as NativeFrame
    if (!parts || !menu) return
    const key = menu.map(item=>item.id).join(',')
    let menuObject = menus.get(key)
    if (!menuObject) {
      menuObject = new MenuContainerProperty({menuItems:menu.map(item=>new MenuItemProperty({itemID:item.id,itemName:item.label}))})
      menus.set(key,menuObject)
    }
    const layout: Layout = {width:576,parts:parts.map(part=>({name:part.id,x:part.x,y:part.y,w:part.w,h:part.h,
      text:part.text,image:part.image ? Uint8Array.from(atob(part.image),c=>c.charCodeAt(0)) : undefined,
      key:part.image}))}
    pending = pending.then(async () => {
      await render(layout,menuObject)
      status.textContent = 'Menu: ' + menu.map(item=>item.label).join(', ')
    }).catch(error => { status.textContent = String(error); console.error(error) })
  }})

  bridge.onEvenHubEvent(event => {
    if (event.menuItemClickEvent) { signal('menu:'+event.menuItemClickEvent.itemID); return }
    const action = actionForEvenHubEvent(event)
    if (action === 'advance') signal('down')
    if (action === 'rewind') signal('up')
    if (action === 'toggle') signal('tap')
  })
  signal('direct')
  signal('start')
}

void run().catch(error => { status.textContent = String(error); console.error(error) })
