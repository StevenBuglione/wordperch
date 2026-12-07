import {MenuContainerProperty,MenuItemProperty,waitForEvenAppBridge} from '@evenrealities/even_hub_sdk'
import {compose,nativeDisplay,type GlassesView} from '../../../src/glasses-layout'
import {actionForEvenHubEvent} from '../../../src/events'
import type {HeadsetFrame} from '../../../src/app'

const endpoint='https://library.wordperch.internal/wordperch/perch-link/peer'
const status=document.querySelector<HTMLParagraphElement>('#status')!
const delay=(ms:number)=>new Promise(resolve=>setTimeout(resolve,ms))
async function connect() {
  const bridge=await waitForEvenAppBridge()
  const render=nativeDisplay(bridge,new MenuContainerProperty({menuItems:[new MenuItemProperty({itemID:1,itemName:"Gateway apps"})]}))
  const client=crypto.randomUUID()
  let session='',shown=0,n=0,closed=false,lastTap=-Infinity
  let pending:{n:number;action:string}[]=[]
  let poll:AbortController|undefined
  let lastNotice=''
  async function notice(message:string){
    status.textContent=message
    if(lastNotice!==message) {
      await render(await compose({kind:'reader',scope:'Perch Gateway',word:'Perch Gateway',foot:message}))
      lastNotice=message
    }
  }
  bridge.onEvenHubEvent(input=>{
    const action=input.menuItemClickEvent?.itemID===1 ? "home" : actionForEvenHubEvent(input)
    if(action==='cleanup'){closed=true;poll?.abort();return}
    if(!session||!shown||!action)return
    const mapped:Record<string,string>={home:'home',toggle:'tap',advance:'down',rewind:'up',exit:'back',assistant:'hold'}
    if(!mapped[action])return
    if(action==='toggle'){
      const now=performance.now()
      if(now-lastTap<160)return
      lastTap=now
    }
    if(pending.length>=32)return
    pending.push({n:++n,action:mapped[action]})
    poll?.abort()
  })
  await notice('Start a glasses session on iPhone')
  while(!closed) {
    const controller=new AbortController()
    poll=controller
    const timeout=setTimeout(()=>controller.abort(),9500)
    try {
      const response=await fetch(endpoint,{method:'POST',headers:{'Content-Type':'application/json'},credentials:'omit',redirect:'error',
        body:JSON.stringify({client,session,shown,events:pending}),signal:controller.signal})
      if(!response.ok){
        const message=response.status===410?'Start a glasses session on iPhone':response.status===409?'Another glasses session is active':'Check Tailscale and gateway access'
        session='';shown=0;n=0;pending=[]
        await notice(message)
        await delay(1000)
        continue
      }
      const state=await response.json() as {session:string;revision:number;frame:HeadsetFrame|null;ack:number}
      if(closed)break
      if(state.session!==session){session=state.session;shown=0;n=0;pending=[]}
      pending=pending.filter(item=>item.n>state.ack)
      if(state.frame && state.revision>shown){
        const f=state.frame
        const view:GlassesView=f.playing?{kind:'playing',word:f.word,size:typeof f.wordSize==='number'?f.wordSize:undefined,ink:f.ink}:
          f.design??{kind:'reader',scope:f.titles,word:f.word,foot:f.status}
        await render(await compose(view),undefined,shown===0)
        shown=state.revision
        lastNotice=''
        status.textContent='Connected to Perch Gateway'
      }
    } catch {
      if(!closed&&!controller.signal.aborted){
        status.textContent='Reconnecting to your gateway…'
        await delay(900)
      }
    } finally {clearTimeout(timeout);if(poll===controller)poll=undefined}
  }
}
void connect().catch(()=>{status.textContent='Open Perch Gateway from Even Hub to use the glasses.'})
